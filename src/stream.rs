//! The subscription stream: the frames one subscription yields, and the live
//! stream that yields them.
//!
//! A subscription is one exchange, on a connection of its own. A Signal whose
//! output answers with a stream (`Stream<State Change>` in its Ethos)
//! generates an `Output` variant holding one [`Frame`] and a capability
//! yielding a [`Stream`]. The answering side reads the stream and sends each
//! frame as one `Delivery::Answer` on the subscription's connection; when the
//! stream finishes, it sends `Delivery::End` with its `Conclusion`.
//!
//! The frames of one stream come in this order:
//!
//! - [`Frame::Opened`] is first, and comes once: the whole state when the
//!   subscription opens, sent even when the state is empty, so a peer can
//!   tell an empty state from a state not yet sent.
//! - [`Frame::Changed`] carries one change to that state, in the order the
//!   changes happened.
//!
//! Nothing falls behind, so no frame says it did: the answering side keeps no
//! queue for a subscriber, and one that is slow misses what came between and
//! is never given anything but the newest. The answering side tells the state
//! whole at `Opened`, as its Nexus keeps it, and then each newest `Changed`;
//! it rebuilds no state and folds by no `Following`.
//!
//! A frame says only what an exchange does not already say: the end of a
//! stream is the end of its exchange, and is no frame.
//!
//! The state a subscriber holds bears [`Following`](crate::Following): it
//! puts each newest `Changed` in the older's place with `Following::after`.
//! The answering side does not fold by it.
//!
//! [`Frame`] and [`Stream`] are generic over the subscription's state and
//! change, so they are written here once, as `Vector` is in Rust; every
//! other type of the layer is declared in `ethos/signal.ethos`, and
//! `Following` in `ethos/library.ethos`. A `Frame` is
//! a wire value and bears what every generated Output bears. A `Stream` is
//! never a wire value: it lives in the answering process.

use std::pin::Pin;
use std::task::{Context, Poll};

/// One frame of a subscription stream, carried on the wire inside an Output.
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum Frame<State, Change> {
    /// The whole state when the subscription opens; first, and once.
    Opened(State),
    /// One change to the state.
    Changed(Change),
}

/// The live stream of one subscription's frames, held by the answering side.
pub struct Stream<State, Change> {
    frames: Pin<Box<dyn futures_core::Stream<Item = Frame<State, Change>> + Send>>,
}

impl<State, Change> futures_core::Stream for Stream<State, Change> {
    type Item = Frame<State, Change>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.frames.as_mut().poll_next(context)
    }
}

impl<State, Change> From<Pin<Box<dyn futures_core::Stream<Item = Frame<State, Change>> + Send>>>
    for Stream<State, Change>
{
    fn from(
        frames: Pin<Box<dyn futures_core::Stream<Item = Frame<State, Change>> + Send>>,
    ) -> Self {
        Self { frames }
    }
}
