//! The lightbox fly-in of the modal dialog: the clicked item appears to grow into the dialog's media
//! and shrinks back on close (backlog row 535).
//!
//! One construction, FLIP as a CSS transition on the media, driven by the open state the dialog
//! already has (`data-entering`, `data-open`, `data-closed`):
//!
//! - The trigger registers its element with a [`LightboxSource`] (`use_lightbox_source`, spread
//!   `source.attributes()` on the element) and the dialog's content wraps the media in a
//!   [`DialogMedia`] that gets the same handle.
//! - On the dialog's first rendered frame (`data-entering`) the media reads two rectangles with
//!   `MountedData::get_client_rect`, the source's and its own, and writes the inverted pose as
//!   `--dx-lightbox-dx`, `--dx-lightbox-dy` and `--dx-lightbox-scale` on itself, with a
//!   `data-dx-lightbox-pose` marker. The stylesheet transitions `translate` and `scale` from that pose
//!   to identity when `data-open` lands, and back to the pose when `data-closed` lands, so a close in
//!   the middle of the entry reverses the flight. No bridge bytes and no JavaScript.
//! - A close re-reads the source's rectangle: a source that is gone (a zero-size rectangle) clears the
//!   pose, so the exit is the plain fade-and-scale and nothing flies to a stale place.
//! - While the media places its pose it holds the dialog's entering state, so `data-open` waits for
//!   it for a bounded time (`place`); a placement that takes longer is dropped.
//! - Without a registered source, a failed read, a pose that lands after `data-open`, reduced motion
//!   (the stylesheet's rules sit under `prefers-reduced-motion: no-preference`) or the native arm
//!   (no `<dialog>`, no page), no pose applies and the plain motion runs.
//!
//! The close hooks into the exit the dialog already has and adds nothing to it: the pose rides the
//! `data-closed` state `use_dialog_open_driver` already sets, and its exit wait is the panel's own
//! transition, which has the same duration.

use dioxus::html::MountedData;
use dioxus::prelude::*;
use dioxus_attributes::attributes;
use std::rc::Rc;

use crate::merge_attributes;

/// The element a dialog's media flies from and back to: a handle the trigger registers on its own
/// element and passes to [`DialogMediaProps::source`].
///
/// Create it with [`use_lightbox_source`] in the component that renders the trigger and spread
/// [`LightboxSource::attributes`] on the element that should appear to grow (the thumbnail, not
/// the whole card). While the media is in flight or open, the element carries
/// `data-dx-lightbox-flying`, which a stylesheet turns into `visibility: hidden` so one image is
/// visible, not two.
#[derive(Clone, Copy, PartialEq)]
pub struct LightboxSource {
    mounted: Signal<Option<Rc<MountedData>>>,
    flying: Signal<bool>,
}

/// Creates the [`LightboxSource`] of one trigger element. A hook: call it unconditionally, once per
/// render.
pub fn use_lightbox_source() -> LightboxSource {
    LightboxSource {
        mounted: use_signal(|| None),
        flying: use_signal(|| false),
    }
}

impl LightboxSource {
    /// The source element's handle, `None` before it is mounted or once the component that created the
    /// source is gone (a virtual list unmounts the item the handle belongs to).
    #[cfg(not(feature = "native"))]
    fn element(&self) -> Option<Rc<MountedData>> {
        self.mounted
            .try_peek()
            .ok()
            .and_then(|mounted| mounted.clone())
    }

    /// Marks the source's item as hidden behind the flying media. A source whose owner is gone has no
    /// item to mark, and the write is skipped.
    fn set_flying(&mut self, flying: bool) {
        if let Ok(mut state) = self.flying.try_write() {
            *state = flying;
        }
    }

    /// The attributes that register an element as the source: its `onmounted` (the handle reads the
    /// element's rectangle through it), `data-dx-lightbox-source` and, while the media is up,
    /// `data-dx-lightbox-flying`.
    pub fn attributes(&self) -> Vec<Attribute> {
        let mut mounted = self.mounted;
        attributes!(div {
            onmounted: move |event: MountedEvent| mounted.set(Some(event.data())),
            "data-dx-lightbox-source": "",
            "data-dx-lightbox-flying": self.flying.cloned().then_some(""),
        })
    }
}

/// The dialog's open state for the media inside it, provided by the modal arm of `DialogContent`.
#[cfg(not(feature = "native"))]
#[derive(Clone, Copy)]
pub(crate) struct DialogEntryState {
    /// The open state the dialog's attributes show: the driver's, with `Open` read as `Entering` while a media holds it.
    pub(crate) state: Memo<crate::state_attrs::OpenState>,
    /// Set by a media that is placing its pose, so `data-open` waits for it.
    pub(crate) hold: Signal<bool>,
}

/// The inverted pose of the media: where the source sits relative to the media's own rendered place,
/// kept with the media's rectangle so a close can recompute it from a fresh source rectangle.
#[cfg(not(feature = "native"))]
#[derive(Clone, Copy, PartialEq, Debug)]
struct Pose {
    media_cx: f64,
    media_cy: f64,
    media_w: f64,
    media_h: f64,
    dx: f64,
    dy: f64,
    scale: f64,
}

#[cfg(not(feature = "native"))]
impl Pose {
    /// `media`: the media's rectangle on the dialog's first frame; `source`: the source's rectangle.
    /// The scale fits the media inside the source (`min` of the two ratios), so a source with another
    /// aspect never shows the media outside it.
    fn new(media: [f64; 4], source: [f64; 4]) -> Self {
        let [mx, my, mw, mh] = media;
        let [sx, sy, sw, sh] = source;
        let media_cx = mx + mw / 2.0;
        let media_cy = my + mh / 2.0;
        Pose {
            media_cx,
            media_cy,
            media_w: mw,
            media_h: mh,
            dx: sx + sw / 2.0 - media_cx,
            dy: sy + sh / 2.0 - media_cy,
            scale: (sw / mw).min(sh / mh),
        }
    }

    /// The same media, a new source rectangle.
    fn with_source(self, source: [f64; 4]) -> Self {
        Pose::new(
            [
                self.media_cx - self.media_w / 2.0,
                self.media_cy - self.media_h / 2.0,
                self.media_w,
                self.media_h,
            ],
            source,
        )
    }

    /// Whether the two poses differ by a visible amount.
    fn differs(&self, other: &Pose) -> bool {
        (self.dx - other.dx).abs() > 0.5
            || (self.dy - other.dy).abs() > 0.5
            || (self.scale - other.scale).abs() > 0.002
    }

    fn style(&self) -> String {
        format!(
            "--dx-lightbox-dx:{:.2}px;--dx-lightbox-dy:{:.2}px;--dx-lightbox-scale:{:.4}",
            self.dx, self.dy, self.scale
        )
    }
}

#[cfg(not(feature = "native"))]
/// `[x, y, width, height]` of an element's client rectangle, `None` for an element that is not laid
/// out (a zero-size rectangle: a removed node, a `display: none` subtree) or a failed read.
async fn read_rect(element: &MountedData) -> Option<[f64; 4]> {
    let rect = element.get_client_rect().await.ok()?;
    let r = [
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    ];
    (r[2] > 0.0 && r[3] > 0.0).then_some(r)
}

/// The props for the [`DialogMedia`] component
#[derive(Props, Clone, PartialEq)]
pub struct DialogMediaProps {
    /// The element the media flies from on open and back to on close. Without one, or in a dialog
    /// that is not a browser modal, the media is a plain wrapper and the dialog's own fade-and-scale
    /// is the whole motion.
    #[props(default)]
    pub source: Option<LightboxSource>,
    /// Additional attributes for the media wrapper.
    #[props(extends = GlobalAttributes)]
    pub attributes: Vec<Attribute>,
    /// The media: typically one `img`.
    pub children: Element,
}

/// # DialogMedia
///
/// Wraps the media inside a dialog's content (the image of a lightbox) so it appears to fly from
/// the registered [`LightboxSource`] on open and back to it on close. It renders a `div` carrying
/// `data-dx-lightbox-media`; the stylesheet (`dialog/style.css`) owns the transition.
///
/// Must be used inside [`DialogContent`](crate::dialog::DialogContent).
///
/// ## Example
///
/// ```rust
/// use dioxus::prelude::*;
/// use dioxus_primitives::dialog::{DialogContent, DialogMedia, DialogRoot, use_lightbox_source};
///
/// #[component]
/// fn Demo() -> Element {
///     let mut open = use_signal(|| false);
///     let source = use_lightbox_source();
///     rsx! {
///         img {
///             src: "thumb.png",
///             onclick: move |_| open.set(true),
///             ..source.attributes(),
///         }
///         DialogRoot {
///             open: open(),
///             on_open_change: move |v| open.set(v),
///             DialogContent {
///                 DialogMedia { source, img { src: "full.png" } }
///             }
///         }
///     }
/// }
/// ```
///
/// ## Styling
///
/// This component is unstyled by default. Data attributes:
/// - `data-dx-lightbox-media`: Always present.
/// - `data-dx-lightbox-pose`: Present once the inverted pose is written (`--dx-lightbox-dx`,
///   `--dx-lightbox-dy`, `--dx-lightbox-scale`).
/// - `data-dx-lightbox-settled`: Present once the dialog has been open.
#[component]
pub fn DialogMedia(props: DialogMediaProps) -> Element {
    let mut element = use_signal(|| None::<Rc<MountedData>>);
    let source = props.source;
    let (pose_style, posed, settled) = use_flight(source, element);
    // The source's image comes back with the media: the dialog unmounts its content after the exit.
    // The source can change while the media lives (a lightbox hands the current slide's source to
    // its media), so the drop clears the one the media last had.
    let mut last_source = use_signal(|| props.source);
    use_drop(move || {
        if let Some(mut source) = *last_source.peek() {
            source.set_flying(false);
        }
    });
    use_effect(use_reactive!(|source| {
        // A source the media handed on stops hiding its item; one it comes back to hides it again
        // when the media already holds a pose for it.
        let previous = *last_source.peek();
        if previous != source {
            if let Some(mut previous) = previous {
                previous.set_flying(false);
            }
            last_source.set(source);
        }
        if let (Some(mut source), true) = (source, posed) {
            source.set_flying(true);
        }
    }));

    let owned = attributes!(div {
        onmounted: move |event: MountedEvent| element.set(Some(event.data())),
        "data-dx-lightbox-media": "",
        "data-dx-lightbox-pose": posed.then_some(""),
        "data-dx-lightbox-settled": settled.then_some(""),
        style: pose_style,
    });
    let merged = merge_attributes(vec![props.attributes, owned]);
    rsx! {
        div { ..merged, {props.children} }
    }
}

/// The media's flight state: the pose style, whether a pose is written, whether the dialog has been
/// open. The native arm has no page and no rectangles, so it never flies.
#[cfg(feature = "native")]
fn use_flight(
    _source: Option<LightboxSource>,
    _element: Signal<Option<Rc<MountedData>>>,
) -> (Option<String>, bool, bool) {
    (None, false, false)
}

/// The media's flight state: the pose style, whether a pose is written, whether the dialog has been
/// open. The effect places the pose on the entering frame and refreshes it on close.
#[cfg(not(feature = "native"))]
fn use_flight(
    source: Option<LightboxSource>,
    element: Signal<Option<Rc<MountedData>>>,
) -> (Option<String>, bool, bool) {
    use crate::state_attrs::OpenState;
    let pose = use_signal(|| None::<Pose>);
    let mut settled = use_signal(|| false);
    let entry = use_hook(try_consume_context::<DialogEntryState>);
    use_effect(move || {
        // The effect follows the open state whether or not a source is held now: a source can arrive
        // while the dialog is open (a lightbox hands it to the slide shown), and the close needs
        // to know the dialog has been open.
        let Some(DialogEntryState { state: entry, hold }) = entry else {
            return;
        };
        let state = entry();
        let Some(source) = source else {
            if state == OpenState::Open && !*settled.peek() {
                settled.set(true);
            }
            return;
        };
        match state {
            OpenState::Entering => {
                if pose.peek().is_none() && !*settled.peek() {
                    spawn(async move {
                        set_hold(hold, true);
                        if place(entry, element, source, pose).await {
                            // The pose is rendered on the entering frame before `data-open` follows, so the
                            // transition has a start.
                            crate::sleep::sleep(PLACE_SETTLE).await;
                        }
                        set_hold(hold, false);
                    });
                }
            }
            OpenState::Open => settled.set(true),
            OpenState::Closed => {
                if pose.peek().is_some() {
                    spawn(async move {
                        refresh(source, pose).await;
                    });
                } else if *settled.peek() {
                    // The media holds a source it was not given on the entering frame (the slide a
                    // lightbox paged to): the pose is made from the two rectangles now.
                    spawn(async move {
                        place_on_close(entry, element, source, pose).await;
                    });
                }
            }
        }
    });
    let current = pose();
    (current.map(|p| p.style()), current.is_some(), settled())
}

/// How long the placement waits between two reads while the dialog is not rendered yet, and how
/// often it tries: the dialog's `showModal()` runs in the effect after the render that saw `open`.
/// The media holds the dialog's entering state while it places (`DialogEntryState::hold`), so the
/// tries are bounded to about 120 ms, after which `data-open` lands without a pose and the plain
/// motion runs.
#[cfg(not(feature = "native"))]
const PLACE_RETRY: std::time::Duration = std::time::Duration::from_millis(6);
#[cfg(not(feature = "native"))]
const PLACE_TRIES: usize = 20;
/// How long the dialog's entering state is held after the pose is written: two frames, so a frame that
/// shows the pose is painted before `data-open` starts the transition.
#[cfg(not(feature = "native"))]
const PLACE_SETTLE: std::time::Duration = std::time::Duration::from_millis(32);

/// Holds or releases the dialog's entering state. The signal belongs to the dialog's panel, which may be gone.
#[cfg(not(feature = "native"))]
fn set_hold(mut hold: Signal<bool>, held: bool) {
    if let Ok(mut state) = hold.try_write() {
        *state = held;
    }
}

/// Reads the two rectangles on the entering frame and writes the pose, unless the dialog has moved
/// on (a pose after `data-open` would pop in instead of flying), and says whether it wrote one. The handles arrive with the
/// elements' `onmounted` events and the media has a rectangle once the dialog is shown, so each try
/// that finds either missing waits and tries again; a source with no rectangle is gone and ends it.
#[cfg(not(feature = "native"))]
async fn place(
    entry: Memo<crate::state_attrs::OpenState>,
    element: Signal<Option<Rc<MountedData>>>,
    mut source: LightboxSource,
    mut pose: Signal<Option<Pose>>,
) -> bool {
    use crate::state_attrs::OpenState;
    for _ in 0..PLACE_TRIES {
        if *entry.peek() != OpenState::Entering {
            return false;
        }
        if let (Some(media), Some(origin)) = (element.peek().clone(), source.element()) {
            if let Some(media_rect) = read_rect(&media).await {
                let Some(source_rect) = read_rect(&origin).await else {
                    return false;
                };
                if *entry.peek() != OpenState::Entering {
                    return false;
                }
                pose.set(Some(Pose::new(media_rect, source_rect)));
                source.set_flying(true);
                return true;
            }
        }
        crate::sleep::sleep(PLACE_RETRY).await;
    }
    false
}

/// On close, for a media that has no pose: reads the two rectangles and writes the pose, unless the
/// dialog has opened again or either element is gone (a zero-size rectangle): then the plain exit runs.
#[cfg(not(feature = "native"))]
async fn place_on_close(
    entry: Memo<crate::state_attrs::OpenState>,
    element: Signal<Option<Rc<MountedData>>>,
    mut source: LightboxSource,
    mut pose: Signal<Option<Pose>>,
) {
    use crate::state_attrs::OpenState;
    let (Some(media), Some(origin)) = (element.peek().clone(), source.element()) else {
        return;
    };
    let (Some(media_rect), Some(source_rect)) = (read_rect(&media).await, read_rect(&origin).await)
    else {
        return;
    };
    if *entry.peek() != OpenState::Closed {
        return;
    }
    pose.set(Some(Pose::new(media_rect, source_rect)));
    source.set_flying(true);
}

/// On close: a source that is gone clears the pose (the plain exit), a source that moved updates it.
#[cfg(not(feature = "native"))]
async fn refresh(mut source: LightboxSource, mut pose: Signal<Option<Pose>>) {
    let Some(origin) = source.element() else {
        return;
    };
    let Some(current) = *pose.peek() else { return };
    match read_rect(&origin).await {
        None => {
            pose.set(None);
            source.set_flying(false);
        }
        Some(rect) => {
            let next = current.with_source(rect);
            if next.differs(&current) {
                pose.set(Some(next));
            }
        }
    }
}

#[cfg(all(test, not(feature = "native")))]
mod tests {
    use super::*;

    #[test]
    fn pose_maps_the_media_onto_the_source() {
        // A 400x300 media at (100, 50); a 100x75 source at (10, 20).
        let pose = Pose::new([100.0, 50.0, 400.0, 300.0], [10.0, 20.0, 100.0, 75.0]);
        assert_eq!(pose.scale, 0.25);
        // Centres: media (300, 200), source (60, 57.5).
        assert_eq!(pose.dx, -240.0);
        assert_eq!(pose.dy, -142.5);
    }

    #[test]
    fn pose_fits_inside_a_source_of_another_aspect() {
        let pose = Pose::new([0.0, 0.0, 400.0, 200.0], [0.0, 0.0, 100.0, 100.0]);
        assert_eq!(pose.scale, 0.25);
    }

    #[test]
    fn a_moved_source_changes_only_the_translation() {
        let pose = Pose::new([100.0, 50.0, 400.0, 300.0], [10.0, 20.0, 100.0, 75.0]);
        let moved = pose.with_source([10.0, 70.0, 100.0, 75.0]);
        assert_eq!(moved.scale, pose.scale);
        assert_eq!(moved.dx, pose.dx);
        assert_eq!(moved.dy, pose.dy + 50.0);
        assert!(moved.differs(&pose));
        assert!(!pose.differs(&pose.with_source([10.2, 20.2, 100.0, 75.0])));
    }

    #[test]
    fn the_style_names_the_three_variables() {
        let pose = Pose::new([0.0, 0.0, 200.0, 200.0], [0.0, 0.0, 100.0, 100.0]);
        assert_eq!(
            pose.style(),
            "--dx-lightbox-dx:-50.00px;--dx-lightbox-dy:-50.00px;--dx-lightbox-scale:0.5000"
        );
    }
}
