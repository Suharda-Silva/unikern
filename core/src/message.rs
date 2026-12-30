use crate::capabilities::{has, CAP_IPC};
use core::cell::UnsafeCell;

pub const QUEUE_CAPACITY: usize = 32;
pub const MAX_MESSAGE_KIND: u32 = 255;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Message {
    pub from: u32,
    pub to: u32,
    pub kind: u32,
    pub payload: u32,
}

impl Message {
    const EMPTY: Self = Self {
        from: 0,
        to: 0,
        kind: 0,
        payload: 0,
    };
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IpcError {
    UnknownSender,
    UnknownRecipient,
    CapabilityDenied,
    InvalidKind,
    QueueFull,
    Empty,
}

impl IpcError {
    pub const fn code(self) -> u32 {
        match self {
            Self::UnknownSender => 2,
            Self::UnknownRecipient => 3,
            Self::CapabilityDenied => 4,
            Self::InvalidKind => 5,
            Self::QueueFull => 6,
            Self::Empty => 7,
        }
    }
}

/// Bounded host-mediated IPC queue.
///
/// Sender identity is validated against the registry by the caller. Until
/// per-module channels exist, the browser host is the trusted mediator and
/// must not let a worker choose another module identity. That limitation is
/// explicit in the ABI and threat model.
#[derive(Clone, Copy, Debug)]
pub struct Queue {
    messages: [Message; QUEUE_CAPACITY],
    len: usize,
    sent: u64,
    dropped: u64,
    denied: u64,
    received: u64,
    last_received: Option<Message>,
}

impl Queue {
    pub const fn new() -> Self {
        Self {
            messages: [Message::EMPTY; QUEUE_CAPACITY],
            len: 0,
            sent: 0,
            dropped: 0,
            denied: 0,
            received: 0,
            last_received: None,
        }
    }

    pub fn init(&mut self) {
        *self = Self::new();
    }

    pub const fn depth(&self) -> usize {
        self.len
    }

    pub fn send_authorized(
        &mut self,
        message: Message,
        sender_capabilities: Option<u32>,
        recipient_exists: bool,
    ) -> Result<(), IpcError> {
        let sender_capabilities = match sender_capabilities {
            Some(capabilities) => capabilities,
            None => {
                self.denied = self.denied.saturating_add(1);
                return Err(IpcError::UnknownSender);
            }
        };
        if !recipient_exists {
            self.denied = self.denied.saturating_add(1);
            return Err(IpcError::UnknownRecipient);
        }
        if message.kind == 0 || message.kind > MAX_MESSAGE_KIND {
            self.denied = self.denied.saturating_add(1);
            return Err(IpcError::InvalidKind);
        }
        if !has(sender_capabilities, CAP_IPC) {
            self.denied = self.denied.saturating_add(1);
            return Err(IpcError::CapabilityDenied);
        }
        if self.len >= QUEUE_CAPACITY {
            self.dropped = self.dropped.saturating_add(1);
            return Err(IpcError::QueueFull);
        }
        self.messages[self.len] = message;
        self.len += 1;
        self.sent = self.sent.saturating_add(1);
        Ok(())
    }

    /// Remove and return the oldest message for `recipient`.
    ///
    /// Messages for other recipients keep their relative order.
    pub fn receive(&mut self, recipient: u32) -> Result<Message, IpcError> {
        let Some(index) = self.messages[..self.len]
            .iter()
            .position(|message| message.to == recipient)
        else {
            return Err(IpcError::Empty);
        };
        let message = self.messages[index];
        let mut cursor = index;
        while cursor + 1 < self.len {
            self.messages[cursor] = self.messages[cursor + 1];
            cursor += 1;
        }
        self.len -= 1;
        self.messages[self.len] = Message::EMPTY;
        self.received = self.received.saturating_add(1);
        self.last_received = Some(message);
        Ok(message)
    }

    pub const fn last_received(&self) -> Option<Message> {
        self.last_received
    }

    pub const fn counters(&self) -> (u64, u64, u64, u64) {
        (self.sent, self.dropped, self.denied, self.received)
    }
}

impl Default for Queue {
    fn default() -> Self {
        Self::new()
    }
}

struct GlobalQueue(UnsafeCell<Queue>);

// Safety: the browser host serialises ABI calls on one JavaScript thread.
// Other adapters must lock or own a local Queue.
unsafe impl Sync for GlobalQueue {}

static QUEUE: GlobalQueue = GlobalQueue(UnsafeCell::new(Queue::new()));

pub fn with<R>(operation: impl FnOnce(&mut Queue) -> R) -> R {
    // Safety: see the Sync justification above. The reference does not escape.
    operation(unsafe { &mut *QUEUE.0.get() })
}

pub fn init() {
    with(|queue| queue.init());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capabilities::CAP_LOG;

    fn message(from: u32, to: u32, payload: u32) -> Message {
        Message {
            from,
            to,
            kind: 1,
            payload,
        }
    }

    #[test]
    fn spoofed_unknown_sender_is_rejected() {
        let mut queue = Queue::new();
        assert_eq!(
            queue.send_authorized(message(999, 2, 123), None, true),
            Err(IpcError::UnknownSender)
        );
        assert_eq!(queue.depth(), 0);
        assert_eq!(queue.counters().2, 1);
    }

    #[test]
    fn sender_without_ipc_capability_is_denied() {
        let mut queue = Queue::new();
        assert_eq!(
            queue.send_authorized(message(2, 1, 1), Some(CAP_LOG), true),
            Err(IpcError::CapabilityDenied)
        );
    }

    #[test]
    fn delivery_is_per_recipient_and_in_order() {
        let mut queue = Queue::new();
        queue
            .send_authorized(message(1, 2, 10), Some(CAP_IPC), true)
            .unwrap();
        queue
            .send_authorized(message(1, 3, 20), Some(CAP_IPC), true)
            .unwrap();
        queue
            .send_authorized(message(1, 2, 30), Some(CAP_IPC), true)
            .unwrap();
        assert_eq!(queue.receive(2).unwrap().payload, 10);
        assert_eq!(queue.receive(2).unwrap().payload, 30);
        assert_eq!(queue.receive(3).unwrap().payload, 20);
        assert_eq!(queue.receive(2), Err(IpcError::Empty));
        assert_eq!(queue.counters(), (3, 0, 0, 3));
    }

    #[test]
    fn full_queue_recovers_after_receive() {
        let mut queue = Queue::new();
        for payload in 0..QUEUE_CAPACITY as u32 {
            queue
                .send_authorized(message(1, 2, payload), Some(CAP_IPC), true)
                .unwrap();
        }
        assert_eq!(
            queue.send_authorized(message(1, 2, 99), Some(CAP_IPC), true),
            Err(IpcError::QueueFull)
        );
        assert_eq!(queue.receive(2).unwrap().payload, 0);
        queue
            .send_authorized(message(1, 2, 99), Some(CAP_IPC), true)
            .unwrap();
        assert_eq!(queue.depth(), QUEUE_CAPACITY);
    }

    #[test]
    fn deterministic_property_queue_invariants_hold() {
        let mut queue = Queue::new();
        let mut seed = 0x0bad_5eed_u32;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for step in 0..10_000_u32 {
            if next() % 3 == 0 {
                let _ = queue.receive(1 + next() % 3);
            } else {
                let sender = 1 + next() % 3;
                let caps = if sender == 1 { Some(CAP_IPC) } else { Some(0) };
                let _ = queue.send_authorized(
                    Message {
                        from: sender,
                        to: 1 + next() % 3,
                        kind: next() % 300,
                        payload: step,
                    },
                    caps,
                    true,
                );
            }
            assert!(queue.depth() <= QUEUE_CAPACITY);
            let (sent, dropped, denied, received) = queue.counters();
            assert_eq!(sent, received + queue.depth() as u64);
            assert!(dropped <= step as u64 + 1);
            assert!(denied <= step as u64 + 1);
        }
    }
}
