//! The fly-in: an item of a collection flies into a dialog and back, on the platform's same-document View
//! Transitions (backlog row 546).
//!
//! The clicked element (the **source**) and the element in the dialog it becomes (the **target**) carry the one
//! `view-transition-name` of a flight, `dx-flight`, for the flight only. The browser captures the source, flies a
//! snapshot of it above everything (the modal `<dialog>` included), morphs its box into the target's and
//! cross-fades it into the live target. No component renders a ghost: the flight is the two elements' own pixels.
//!
//! ```rust,ignore
//! let flight = use_flight();                              // one per collection, keyed by item
//! img { ..flight.source(i), src: thumb }                  // where item `i` flies from and back to
//! Dialog { flight: flight.at(shown), ..                   // the dialog that opens and closes with a flight
//!     FlightTarget { flight, item: shown, ready, img { src: full } }   // where it lands
//! }
//! ```
//!
//! - **Open.** The dialog holds its open state back while the page captures the screen with the source
//!   named, then opens. The page stays as it was captured (the update callback's promise is pending) until the
//!   target of the item reports [`FlightTargetProps::ready`] (a carousel positioned at the slide) and its
//!   images are decoded, or [`BOUND`]: the name moves to the target and the browser flies.
//! - **Close.** During the entry the flight plays back: the pseudo-elements' own animations reverse, and the
//!   dialog closes when the flight has ended (`data-dx-flight="reverse"` hides it in the frame the transition
//!   ends). Otherwise (after the entry, or after an open without a flight) a new flight runs from the target
//!   of the item shown to that item's source, and the dialog closes inside it with no exit of its own.
//! - **Without a flight.** No View Transitions, `prefers-reduced-motion: reduce`, a source that is not on screen
//!   (a virtual list dropped the item, or it is scrolled out of the window) or the native arm: the dialog opens
//!   and closes with its plain motion.
//!
//! The page side is one session command of the bridge (`FlightStep`: start, land, reverse); the decision of
//! what the dialog does next is `Gate`, a pure state machine.

use dioxus::prelude::*;
use dioxus_attributes::attributes;
use std::collections::HashMap;

use crate::merge_attributes;

/// The fly-in handle of one collection: its items are the sources, a dialog's [`FlightTarget`] the target.
/// Create it with [`use_flight`] in the component that renders the collection and the dialog.
#[derive(Clone, Copy, PartialEq)]
pub struct Flight {
    id: Signal<String>,
    /// The `ready` of each mounted target, by item.
    ready: Signal<HashMap<usize, bool>>,
}

/// Creates the [`Flight`] of one collection. A hook: call it unconditionally, once per render.
pub fn use_flight() -> Flight {
    Flight {
        id: crate::use_unique_id(),
        ready: use_signal(HashMap::new),
    }
}

/// A flight and the item it is about: the `flight` of a dialog (`DialogRootProps::flight`), made by
/// [`Flight::at`]. The dialog flies from and back to the source of this item when it opens and closes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FlightAt {
    flight: Flight,
    item: usize,
}

impl std::fmt::Debug for Flight {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Flight")
            .field("id", &self.id.peek())
            .finish()
    }
}

impl Flight {
    /// The attributes that make an element the source of `item`: spread them on the element that appears to
    /// grow (the thumbnail's image, not the whole card). A data attribute only; the name is set by the page
    /// for the flight's duration.
    pub fn source(&self, item: usize) -> Vec<Attribute> {
        attributes!(div {
            "data-dx-flight-source": self.slot(item),
        })
    }

    /// This flight about `item`, for a dialog's `flight` prop.
    pub fn at(&self, item: usize) -> FlightAt {
        FlightAt {
            flight: *self,
            item,
        }
    }

    /// Records the `ready` of the target of `item` (`None`: unmounted). The map belongs to the caller's scope,
    /// which may be gone; an unchanged value writes nothing.
    fn publish(&self, item: usize, ready: Option<bool>) {
        let mut map = self.ready;
        let same = map.try_peek().is_ok_and(|m| m.get(&item).copied() == ready);
        if same {
            return;
        }
        let written = map.try_write();
        if let Ok(mut map) = written {
            match ready {
                Some(ready) => map.insert(item, ready),
                None => map.remove(&item),
            };
        }
    }

    fn slot(&self, item: usize) -> String {
        format!("{}-{item}", self.id.peek())
    }

    #[cfg(not(feature = "native"))]
    fn source_of(&self, item: usize) -> crate::bridge::Target {
        crate::bridge::Target::selector(format!("[data-dx-flight-source=\"{}\"]", self.slot(item)))
    }

    #[cfg(not(feature = "native"))]
    fn target_of(&self, item: usize) -> crate::bridge::Target {
        crate::bridge::Target::selector(format!("[data-dx-flight-target=\"{}\"]", self.slot(item)))
    }

    #[cfg(not(feature = "native"))]
    fn is_ready(&self, item: usize) -> bool {
        self.ready.read().get(&item).copied().unwrap_or(false)
    }
}

impl FlightAt {
    /// The item.
    pub fn item(&self) -> usize {
        self.item
    }
}

/// The props for the [`FlightTarget`] component
#[derive(Props, Clone, PartialEq)]
pub struct FlightTargetProps {
    /// The flight this element is a target of.
    pub flight: Flight,
    /// The item it shows.
    pub item: usize,
    /// Whether the element is in place: the open keeps the page as captured until it is (a carousel positioned at
    /// the slide), for at most [`BOUND`]. Defaults to `true`: in place once mounted.
    #[props(default = ReadSignal::new(Signal::new(true)))]
    pub ready: ReadSignal<bool>,
    /// Additional attributes for the wrapper.
    #[props(extends = GlobalAttributes)]
    pub attributes: Vec<Attribute>,
    /// The content the source turns into: typically one `img`.
    pub children: Element,
}

/// # FlightTarget
///
/// Where an item of a [`Flight`] lands in a dialog: a `div` with `data-dx-flight-target` around the content.
/// Size the wrapper to the content (it is the box the flight morphs into).
///
/// ## Example
///
/// ```rust
/// use dioxus::prelude::*;
/// use dioxus_primitives::dialog::{DialogContent, DialogRoot};
/// use dioxus_primitives::flight::{use_flight, FlightTarget};
///
/// #[component]
/// fn Demo() -> Element {
///     let mut open = use_signal(|| false);
///     let flight = use_flight();
///     rsx! {
///         img { src: "thumb.png", onclick: move |_| open.set(true), ..flight.source(0) }
///         DialogRoot {
///             open: open(),
///             on_open_change: move |v| open.set(v),
///             flight: flight.at(0),
///             DialogContent {
///                 FlightTarget { flight, item: 0, img { src: "full.png" } }
///             }
///         }
///     }
/// }
/// ```
///
/// ## Styling
///
/// The flight's pseudo-elements are `::view-transition-group(dx-flight)`, `-image-pair(dx-flight)`,
/// `-old(dx-flight)` and `-new(dx-flight)`. Data attributes:
/// - `data-dx-flight-target`: Always present.
#[component]
pub fn FlightTarget(props: FlightTargetProps) -> Element {
    let flight = props.flight;
    let item = props.item;
    let ready = props.ready;
    use_effect(move || {
        let now = ready();
        flight.publish(item, Some(now));
    });
    use_drop(move || flight.publish(item, None));
    let merged = merge_attributes(vec![
        props.attributes,
        attributes!(div {
            "data-dx-flight-target": flight.slot(item),
        }),
    ]);
    rsx! {
        div { ..merged, {props.children} }
    }
}

/// How long an open keeps the captured page on screen at most while its target is not ready; the page captures the
/// new state itself at this bound, so a late or wedged Rust side never keeps the screen frozen longer.
pub const BOUND: std::time::Duration = std::time::Duration::from_millis(300);

/// The pure state machine of a dialog with a flight. The native arm has no page and shows `open`, so only the
/// browser-engine arm and the tests run it.
#[cfg(any(not(feature = "native"), test))]
mod gate {
    /// The direction of a flight.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub(crate) enum Dir {
        /// From the source into the dialog.
        Open,
        /// From the dialog back to the source.
        Close,
    }

    /// Where a dialog's flight is.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub(crate) enum Phase {
        /// No flight: the dialog shows what it was last told.
        Idle,
        /// The page was asked to start; its answer is pending.
        Starting(Dir, usize),
        /// The page is captured and stays on screen; the open waits for its target.
        Captured(Dir, usize),
        /// The flight runs.
        Flying(Dir, usize),
        /// The entry plays back to its source.
        Reversing,
    }

    /// What a dialog's flight state renders on the `<dialog>`: `data-dx-flight`.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
    pub(crate) enum Mark {
        /// The dialog's own motion.
        #[default]
        None,
        /// A flight moves the dialog: it shows and hides with no transition of its own (`""`).
        Flight,
        /// The entry plays back: the dialog is hidden once the transition has ended (`"reverse"`).
        Reverse,
    }

    impl Mark {
        pub(crate) fn attr(self) -> Option<&'static str> {
            match self {
                Mark::None => None,
                Mark::Flight => Some(""),
                Mark::Reverse => Some("reverse"),
            }
        }
    }

    /// A step for the page, by item: translated into a [`crate::bridge::FlightStep`] when it is sent.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub(crate) enum Out {
        /// Start a flight in this direction for this item.
        Start(Dir, usize),
        /// Land the flight in this direction for this item.
        Land(Dir, usize),
        /// Play the entry back.
        Reverse,
    }

    /// What the page reported.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub(crate) enum Report {
        Plain,
        Captured,
        Finished,
    }

    /// The decision of a dialog with a flight: whether it is shown, how it is marked and what the page is asked
    /// next, from the caller's `open`, the item and its target's `ready`, and the page's reports.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub(crate) struct Gate {
        pub(crate) phase: Phase,
        /// The open state the dialog renders.
        pub(crate) shown: bool,
        pub(crate) mark: Mark,
    }

    impl Gate {
        pub(crate) fn new(open: bool) -> Self {
            Gate {
                phase: Phase::Idle,
                shown: open,
                mark: Mark::None,
            }
        }

        /// The caller's state changed (or the page's last report was taken): what the dialog does next.
        /// `item` is the flight's item, `None` without a flight; `ready` reads a target's `ready`.
        pub(crate) fn tick(
            &mut self,
            open: bool,
            item: Option<usize>,
            ready: impl Fn(usize) -> bool,
        ) -> Option<Out> {
            match self.phase {
                Phase::Idle => match item {
                    None => {
                        self.shown = open;
                        None
                    }
                    Some(item) if open && !self.shown => {
                        self.mark = Mark::None;
                        self.phase = Phase::Starting(Dir::Open, item);
                        Some(Out::Start(Dir::Open, item))
                    }
                    Some(item) if !open && self.shown => {
                        self.phase = Phase::Starting(Dir::Close, item);
                        Some(Out::Start(Dir::Close, item))
                    }
                    Some(_) => None,
                },
                Phase::Captured(Dir::Open, _) if !open => {
                    self.phase = Phase::Reversing;
                    self.mark = Mark::Reverse;
                    Some(Out::Reverse)
                }
                Phase::Captured(Dir::Open, item) if ready(item) => {
                    self.phase = Phase::Flying(Dir::Open, item);
                    Some(Out::Land(Dir::Open, item))
                }
                Phase::Flying(Dir::Open, _) if !open => {
                    self.phase = Phase::Reversing;
                    self.mark = Mark::Reverse;
                    Some(Out::Reverse)
                }
                _ => None,
            }
        }

        /// The page reported `report`; `open` is the caller's state now.
        pub(crate) fn report(&mut self, report: Report, open: bool) -> Option<Out> {
            match (report, self.phase) {
                (Report::Plain, Phase::Starting(Dir::Open, _)) => {
                    self.phase = Phase::Idle;
                    self.shown = open;
                    None
                }
                (Report::Plain, Phase::Starting(Dir::Close, _)) => {
                    self.phase = Phase::Idle;
                    self.mark = Mark::None;
                    self.shown = open;
                    None
                }
                (Report::Captured, Phase::Starting(Dir::Open, item)) if open => {
                    self.phase = Phase::Captured(Dir::Open, item);
                    self.mark = Mark::Flight;
                    self.shown = true;
                    None
                }
                (Report::Captured, Phase::Starting(Dir::Open, item)) => {
                    // closed before the capture: the flight lands on nothing and ends where it left from
                    self.phase = Phase::Flying(Dir::Close, item);
                    Some(Out::Land(Dir::Open, item))
                }
                (Report::Captured, Phase::Starting(Dir::Close, item)) => {
                    self.phase = Phase::Flying(Dir::Close, item);
                    self.mark = Mark::Flight;
                    self.shown = false;
                    Some(Out::Land(Dir::Close, item))
                }
                (Report::Finished, Phase::Reversing) => {
                    self.phase = Phase::Idle;
                    self.shown = false;
                    None
                }
                (Report::Finished, Phase::Flying(..) | Phase::Captured(..)) => {
                    self.phase = Phase::Idle;
                    None
                }
                _ => None,
            }
        }
    }
}
#[cfg(not(feature = "native"))]
use gate::{Dir, Gate, Out, Phase, Report};

/// A dialog's open state through its flight: what `DialogRoot` renders and drives the `<dialog>` with.
#[derive(Clone, Copy)]
pub(crate) struct DialogFlight {
    /// The open state the dialog renders.
    pub(crate) shown: Memo<bool>,
    /// `data-dx-flight` on the `<dialog>`.
    pub(crate) mark: Memo<Option<&'static str>>,
}

/// The native arm has no page: the dialog shows `open`.
#[cfg(feature = "native")]
pub(crate) fn use_dialog_flight(
    open: Memo<bool>,
    _at: ReadSignal<Option<FlightAt>>,
) -> DialogFlight {
    DialogFlight {
        shown: open,
        mark: use_memo(|| None),
    }
}

/// Runs a dialog's [`Gate`]: a session for the page side, opened at the first flight, the gate's steps sent
/// after the render that made them (so a mark or a hidden dialog is in the DOM before the page acts on it).
#[cfg(not(feature = "native"))]
pub(crate) fn use_dialog_flight(
    open: Memo<bool>,
    at: ReadSignal<Option<FlightAt>>,
) -> DialogFlight {
    use crate::bridge::Subscription;
    use std::cell::RefCell;
    use std::rc::Rc;

    let mut gate = use_signal(|| Gate::new(*open.peek()));
    // The steps not sent yet, and a count that wakes the effect that sends them.
    let mut queue = use_hook(|| CopyValue::new(Vec::<(Flight, Out)>::new()));
    let mut queued = use_signal(|| 0u64);
    let session = use_hook(|| Rc::new(RefCell::new(None::<Subscription>)));

    // One decision: the page's report if there is one, then the caller's state. `ready` reads the targets.
    let mut decide = move |report: Option<Report>, open: bool, at: Option<FlightAt>| {
        let mut next = *gate.peek();
        let mut outs = Vec::new();
        if let Some(report) = report {
            outs.extend(next.report(report, open));
        }
        outs.extend(next.tick(open, at.map(|a| a.item), |item| {
            at.is_some_and(|a| a.flight.is_ready(item))
        }));
        if next != *gate.peek() {
            gate.set(next);
        }
        if let (false, Some(at)) = (outs.is_empty(), at) {
            queue
                .write()
                .extend(outs.into_iter().map(|out| (at.flight, out)));
            *queued.write() += 1;
        }
    };

    // The caller's state, the item and the `ready` of the flight's targets (read here, so a target that reports after
    // the capture runs the effect again).
    use_effect(move || {
        let at = at();
        if let Some(at) = at {
            at.flight.ready.read();
        }
        decide(None, open(), at);
    });

    // The steps, after the render that made them.
    use_effect(move || {
        let _ = queued();
        let steps = std::mem::take(&mut *queue.write());
        if steps.is_empty() {
            return;
        }
        send(&session, steps, move |report| {
            decide(Some(report), *open.peek(), *at.peek())
        });
    });

    let with_flight = use_memo(move || at().is_some() || gate().phase != Phase::Idle);
    DialogFlight {
        shown: use_memo(move || if with_flight() { gate().shown } else { open() }),
        mark: use_memo(move || gate().mark.attr()),
    }
}

/// Sends `steps` on the dialog's flight session, opening it (with `on_report` as its reports' handler) the first time.
#[cfg(not(feature = "native"))]
fn send(
    session: &std::rc::Rc<std::cell::RefCell<Option<crate::bridge::Subscription>>>,
    steps: Vec<(Flight, Out)>,
    mut on_report: impl FnMut(Report) + 'static,
) {
    use crate::bridge::{FlightMessage, FlightReport};
    let mut held = session.borrow_mut();
    let subscription = held.get_or_insert_with(|| {
        crate::bridge::Session::new().open(move |message: FlightMessage| {
            on_report(match message.flight {
                FlightReport::Plain => Report::Plain,
                FlightReport::Captured => Report::Captured,
                FlightReport::Finished => Report::Finished,
            })
        })
    });
    let commands: Vec<_> = steps
        .into_iter()
        .map(|(flight, out)| crate::bridge::Command::Flight(step(flight, out)))
        .collect();
    subscription.send(&commands);
}

/// The page's step for `out` of `flight`.
#[cfg(not(feature = "native"))]
fn step(flight: Flight, out: Out) -> crate::bridge::FlightStep {
    use crate::bridge::FlightStep;
    let bound_ms = BOUND.as_millis() as u32;
    match out {
        Out::Start(Dir::Open, item) => FlightStep::Start {
            from: flight.source_of(item),
            to: None,
            bound_ms,
        },
        Out::Start(Dir::Close, item) => FlightStep::Start {
            from: flight.target_of(item),
            to: Some(flight.source_of(item)),
            bound_ms,
        },
        Out::Land(Dir::Open, item) => FlightStep::Land {
            to: flight.target_of(item),
        },
        Out::Land(Dir::Close, item) => FlightStep::Land {
            to: flight.source_of(item),
        },
        Out::Reverse => FlightStep::Reverse,
    }
}

#[cfg(test)]
mod tests {
    use super::gate::*;

    const READY: fn(usize) -> bool = |_| true;
    const NOT_READY: fn(usize) -> bool = |_| false;

    #[test]
    fn without_a_flight_the_dialog_shows_open() {
        let mut gate = Gate::new(false);
        assert_eq!(gate.tick(true, None, READY), None);
        assert!(gate.shown);
        assert_eq!(gate.tick(false, None, READY), None);
        assert!(!gate.shown);
    }

    #[test]
    fn an_open_waits_for_the_capture_and_lands_when_the_target_is_ready() {
        let mut gate = Gate::new(false);
        assert_eq!(
            gate.tick(true, Some(3), READY),
            Some(Out::Start(Dir::Open, 3))
        );
        assert!(!gate.shown, "the page is captured before the dialog opens");
        assert_eq!(gate.report(Report::Captured, true), None);
        assert!(gate.shown);
        assert_eq!(gate.mark, Mark::Flight);
        let mut waiting = gate;
        assert_eq!(waiting.tick(true, Some(3), NOT_READY), None);
        assert_eq!(
            gate.tick(true, Some(3), READY),
            Some(Out::Land(Dir::Open, 3))
        );
        assert_eq!(gate.report(Report::Finished, true), None);
        assert_eq!(gate.phase, Phase::Idle);
        assert!(gate.shown);
    }

    #[test]
    fn a_plain_answer_opens_and_closes_with_the_dialogs_own_motion() {
        let mut gate = Gate::new(false);
        gate.tick(true, Some(0), READY);
        gate.report(Report::Plain, true);
        assert!(gate.shown);
        assert_eq!(gate.mark, Mark::None);
        assert_eq!(
            gate.tick(false, Some(0), READY),
            Some(Out::Start(Dir::Close, 0))
        );
        gate.report(Report::Plain, false);
        assert!(!gate.shown);
        assert_eq!(gate.mark, Mark::None, "the dialog's own exit runs");
    }

    #[test]
    fn a_close_during_the_entry_reverses_and_hides_the_dialog_at_the_end() {
        let mut gate = Gate::new(false);
        gate.tick(true, Some(1), READY);
        gate.report(Report::Captured, true);
        gate.tick(true, Some(1), READY);
        assert_eq!(gate.tick(false, Some(1), READY), Some(Out::Reverse));
        assert_eq!(gate.mark, Mark::Reverse);
        assert!(
            gate.shown,
            "the dialog stays until the flight has played back"
        );
        gate.report(Report::Finished, false);
        assert!(!gate.shown);
        assert_eq!(gate.mark, Mark::Reverse, "the exit stays instant");
    }

    #[test]
    fn a_close_while_the_captured_page_is_held_reverses_too() {
        let mut gate = Gate::new(false);
        gate.tick(true, Some(1), READY);
        gate.report(Report::Captured, true);
        assert_eq!(gate.tick(false, Some(1), NOT_READY), Some(Out::Reverse));
        assert_eq!(gate.phase, Phase::Reversing);
    }

    #[test]
    fn a_close_after_the_entry_flies_to_the_source_of_the_item_shown() {
        let mut gate = Gate::new(false);
        gate.tick(true, Some(1), READY);
        gate.report(Report::Captured, true);
        gate.tick(true, Some(1), READY);
        gate.report(Report::Finished, true);
        assert_eq!(
            gate.tick(false, Some(4), READY),
            Some(Out::Start(Dir::Close, 4))
        );
        assert!(gate.shown, "the open dialog is the first capture");
        assert_eq!(
            gate.report(Report::Captured, false),
            Some(Out::Land(Dir::Close, 4))
        );
        assert!(!gate.shown);
        gate.report(Report::Finished, false);
        assert_eq!(gate.phase, Phase::Idle);
    }

    #[test]
    fn a_close_with_no_source_on_screen_is_plain() {
        let mut gate = Gate::new(false);
        gate.tick(true, Some(1), READY);
        gate.report(Report::Captured, true);
        gate.tick(true, Some(1), READY);
        gate.report(Report::Finished, true);
        gate.tick(false, Some(9), READY);
        gate.report(Report::Plain, false);
        assert!(!gate.shown);
        assert_eq!(gate.mark, Mark::None, "the dialog's own exit runs");
    }

    #[test]
    fn a_close_before_the_capture_lands_on_nothing() {
        let mut gate = Gate::new(false);
        gate.tick(true, Some(2), READY);
        assert_eq!(
            gate.report(Report::Captured, false),
            Some(Out::Land(Dir::Open, 2))
        );
        assert!(!gate.shown);
        gate.report(Report::Finished, false);
        assert_eq!(gate.phase, Phase::Idle);
    }

    #[test]
    fn a_dialog_opened_plainly_closes_into_an_item_on_screen() {
        let mut gate = Gate::new(false);
        gate.tick(true, Some(0), READY);
        gate.report(Report::Plain, true);
        gate.tick(false, Some(1), READY);
        assert_eq!(
            gate.report(Report::Captured, false),
            Some(Out::Land(Dir::Close, 1))
        );
        assert_eq!(
            gate.mark,
            Mark::Flight,
            "the dialog hides inside the flight"
        );
        assert!(!gate.shown);
    }

    #[test]
    fn the_next_open_starts_from_the_dialogs_own_motion() {
        let mut gate = Gate::new(false);
        gate.tick(true, Some(1), READY);
        gate.report(Report::Captured, true);
        gate.tick(false, Some(1), READY);
        gate.report(Report::Finished, false);
        gate.tick(true, Some(2), READY);
        assert_eq!(gate.mark, Mark::None);
    }

    #[test]
    fn the_mark_renders_its_data_dx_flight_value() {
        assert_eq!(Mark::None.attr(), None);
        assert_eq!(Mark::Flight.attr(), Some(""));
        assert_eq!(Mark::Reverse.attr(), Some("reverse"));
    }
}
