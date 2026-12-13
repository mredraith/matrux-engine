//! Event infrastructure for the Matrux Engine workspace.
//!
//! This crate provides generic event-related abstractions and delivery
//! infrastructure. Events describing specific gameplay actions belong in
//! the gameplay crate that owns those actions.

use std::any::{Any, TypeId};
use std::collections::HashMap;

type EventListener = Box<dyn FnMut(&dyn Any)>;
type EventListeners = HashMap<TypeId, Vec<EventListener>>;

/// A synchronous dispatcher for typed events.
///
/// Listeners are called in the order they were registered. Each event is
/// delivered only to listeners registered for its exact concrete type.
///
/// The bus owns its listeners. A listener remains registered for the
/// lifetime of the bus.
#[derive(Default)]
pub struct EventBus {
    listeners: EventListeners,
}

impl EventBus {
    /// Creates an empty event bus.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a listener for events of type `E`.
    ///
    /// The listener receives an immutable reference to each published event.
    /// Listener registration order determines delivery order.
    pub fn subscribe<E, F>(&mut self, mut listener: F)
    where
        E: 'static,
        F: FnMut(&E) + 'static,
    {
        let wrapped_listener = move |event: &dyn Any| {
            if let Some(event) = event.downcast_ref::<E>() {
                listener(event);
            }
        };

        self.listeners
            .entry(TypeId::of::<E>())
            .or_default()
            .push(Box::new(wrapped_listener));
    }

    /// Publishes an event to every listener registered for its type.
    ///
    /// Delivery is synchronous. The method returns after all listeners have
    /// been called.
    pub fn publish<E>(&mut self, event: E)
    where
        E: 'static,
    {
        if let Some(listeners) = self.listeners.get_mut(&TypeId::of::<E>()) {
            for listener in listeners {
                listener(&event);
            }
        }
    }
    /// Returns the number of listeners registered for event type `E`.
    pub fn listener_count<E: 'static>(&self) -> usize {
        self.listeners.get(&TypeId::of::<E>()).map_or(0, Vec::len)
    }

    /// Returns whether any listeners are registered for event type `E`.
    pub fn has_listeners<E: 'static>(&self) -> bool {
        self.listener_count::<E>() > 0
    }
}

#[cfg(test)]
mod tests {
    use super::EventBus;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Debug, PartialEq, Eq)]
    struct TestEvent {
        value: u32,
    }

    #[derive(Debug, PartialEq, Eq)]
    struct OtherEvent {
        value: u32,
    }

    #[test]
    fn creates_an_empty_event_bus() {
        let mut bus = EventBus::new();

        bus.publish(TestEvent { value: 42 });
    }

    #[test]
    fn delivers_event_to_subscriber() {
        let mut bus = EventBus::new();
        let received = Rc::new(RefCell::new(Vec::new()));

        let received_by_listener = Rc::clone(&received);

        bus.subscribe::<TestEvent, _>(move |event| {
            received_by_listener.borrow_mut().push(event.value);
        });

        bus.publish(TestEvent { value: 42 });

        assert_eq!(*received.borrow(), vec![42]);
    }

    #[test]
    fn delivers_event_to_multiple_subscribers() {
        let mut bus = EventBus::new();
        let first = Rc::new(RefCell::new(Vec::new()));
        let second = Rc::new(RefCell::new(Vec::new()));

        let first_listener = Rc::clone(&first);
        let second_listener = Rc::clone(&second);

        bus.subscribe::<TestEvent, _>(move |event| {
            first_listener.borrow_mut().push(event.value);
        });

        bus.subscribe::<TestEvent, _>(move |event| {
            second_listener.borrow_mut().push(event.value);
        });

        bus.publish(TestEvent { value: 7 });

        assert_eq!(*first.borrow(), vec![7]);
        assert_eq!(*second.borrow(), vec![7]);
    }

    #[test]
    fn delivers_events_in_subscription_order() {
        let mut bus = EventBus::new();
        let received = Rc::new(RefCell::new(Vec::new()));

        let first_listener = Rc::clone(&received);
        bus.subscribe::<TestEvent, _>(move |_| {
            first_listener.borrow_mut().push(1);
        });

        let second_listener = Rc::clone(&received);
        bus.subscribe::<TestEvent, _>(move |_| {
            second_listener.borrow_mut().push(2);
        });

        let third_listener = Rc::clone(&received);
        bus.subscribe::<TestEvent, _>(move |_| {
            third_listener.borrow_mut().push(3);
        });

        bus.publish(TestEvent { value: 0 });

        assert_eq!(*received.borrow(), vec![1, 2, 3]);
    }

    #[test]
    fn does_not_deliver_events_to_different_event_types() {
        let mut bus = EventBus::new();
        let test_events = Rc::new(RefCell::new(Vec::new()));
        let other_events = Rc::new(RefCell::new(Vec::new()));

        let test_listener = Rc::clone(&test_events);
        bus.subscribe::<TestEvent, _>(move |event| {
            test_listener.borrow_mut().push(event.value);
        });

        let other_listener = Rc::clone(&other_events);
        bus.subscribe::<OtherEvent, _>(move |event| {
            other_listener.borrow_mut().push(event.value);
        });

        bus.publish(TestEvent { value: 10 });
        bus.publish(OtherEvent { value: 20 });

        assert_eq!(*test_events.borrow(), vec![10]);
        assert_eq!(*other_events.borrow(), vec![20]);
    }

    #[test]
    fn delivers_multiple_events_to_the_same_subscriber() {
        let mut bus = EventBus::new();
        let received = Rc::new(RefCell::new(Vec::new()));

        let listener = Rc::clone(&received);
        bus.subscribe::<TestEvent, _>(move |event| {
            listener.borrow_mut().push(event.value);
        });

        bus.publish(TestEvent { value: 1 });
        bus.publish(TestEvent { value: 2 });
        bus.publish(TestEvent { value: 3 });

        assert_eq!(*received.borrow(), vec![1, 2, 3]);
    }
}
