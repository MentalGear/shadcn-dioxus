//! The keyboard decision of `Calendar` and `RangeCalendar`, as one pure function.
//!
//! A core module (`scripts/check-core-purity.core.tsv`): every non-test function here reads no signal, calls no
//! runtime and touches no event, and `scripts/check-core-purity.sh` holds it to that. The handlers in `single.rs` and
//! `range.rs` read the grid state into a [`KeyGrid`], call [`calendar_key_outcome`] and apply the returned
//! [`CalendarKeyOutcome`]: they decide nothing themselves.
use super::*;

/// The calendar a key press belongs to. The two calendars share every key; they differ in two places, both carried here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum CalendarKind {
    /// `Calendar`: the arrows move from the focused date; `Escape` is not handled.
    Single,
    /// `RangeCalendar`: while a range is being picked (an anchor and a highlighted range), the arrows move from the
    /// range end that is not the anchor; `Escape` abandons the half-picked range.
    Range {
        highlighted: Option<DateRange>,
        anchor: Option<Date>,
    },
}

/// The state of the day grid a key press is decided against.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct KeyGrid {
    /// The focused date, `None` when no day holds focus.
    pub focused: Option<Date>,
    /// The first visible month (any day of it).
    pub view_date: Date,
    /// How many months the views show side by side.
    pub visible_months: u8,
    /// The selectable bounds.
    pub enabled: DateRange,
    /// The text direction, which mirrors `ArrowLeft` and `ArrowRight`.
    pub direction: Direction,
}

/// What the handler does after a key press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum CalendarKeyOutcome {
    /// The key is not handled: the browser keeps it.
    Ignore,
    /// The key is handled and nothing changes (a month step that leaves the calendar's years).
    Consume,
    /// The key is handled and focus leaves the grid (a day step off the end of time).
    ClearFocus,
    /// The key is handled: show `view_date` when it is `Some`, and focus `focus` when it is `Some`. `focus` is `None`
    /// for a date outside the selectable bounds, which the view still follows.
    MoveFocus {
        view_date: Option<Date>,
        focus: Option<Date>,
    },
    /// `Escape` in a range calendar: drop the anchor and restore the selected range. The browser keeps the key.
    ResetSelection,
}

impl CalendarKeyOutcome {
    /// Whether the handler cancels the browser's own action for the key.
    pub(super) fn prevents_default(self) -> bool {
        !matches!(self, Self::Ignore | Self::ResetSelection)
    }
}

/// The date an arrow key moves from: the focused date, or, in a range calendar with a range in progress, the end of the
/// highlighted range the anchor does not sit on.
fn origin_date(focused: Date, kind: CalendarKind) -> Date {
    match kind {
        CalendarKind::Range {
            highlighted: Some(range),
            anchor: Some(anchor),
        } => {
            if anchor != range.start {
                range.start
            } else {
                range.end
            }
        }
        _ => focused,
    }
}

/// The month to show so that `date` is visible: one month back before the view, one forward at or after its end.
fn view_after_move(date: Date, grid: KeyGrid) -> Option<Date> {
    let first = grid.view_date.replace_day(1).unwrap_or(grid.view_date);
    if date < first {
        return Some(previous_month(first).unwrap_or(first));
    }
    let end = nth_month_next(first, grid.visible_months).unwrap_or(first);
    if date >= end {
        return Some(next_month(first).unwrap_or(first));
    }
    None
}

/// The outcome of moving to `target`: `None` clears focus, a date follows the view and takes focus inside the bounds.
fn move_outcome(target: Option<Date>, grid: KeyGrid) -> CalendarKeyOutcome {
    match target {
        None => CalendarKeyOutcome::ClearFocus,
        Some(date) => CalendarKeyOutcome::MoveFocus {
            view_date: view_after_move(date, grid),
            focus: if grid.enabled.contains(date) {
                Some(date)
            } else {
                None
            },
        },
    }
}

/// The outcome of a key press on the day grid. Arrows step a day (mirrored under RTL) or, with `shift`, a month
/// for `ArrowUp` and `ArrowDown`, which otherwise step a week.
pub(super) fn calendar_key_outcome(
    key: &Key,
    shift: bool,
    grid: KeyGrid,
    kind: CalendarKind,
) -> CalendarKeyOutcome {
    let Some(focused) = grid.focused else {
        return CalendarKeyOutcome::Ignore;
    };
    let origin = origin_date(focused, kind);
    let week = time::Duration::days(7);
    match key {
        Key::ArrowLeft | Key::ArrowRight => match grid.direction.resolve_horizontal(key) {
            Some(HorizontalNav::Next) => move_outcome(origin.next_day(), grid),
            Some(HorizontalNav::Prev) => move_outcome(origin.previous_day(), grid),
            None => CalendarKeyOutcome::Consume,
        },
        Key::ArrowUp if shift => match previous_month(origin) {
            Some(date) => move_outcome(Some(date), grid),
            None => CalendarKeyOutcome::Consume,
        },
        Key::ArrowUp => move_outcome(Some(origin.saturating_sub(week)), grid),
        Key::ArrowDown if shift => match next_month(origin) {
            Some(date) => move_outcome(Some(date), grid),
            None => CalendarKeyOutcome::Consume,
        },
        Key::ArrowDown => move_outcome(Some(origin.saturating_add(week)), grid),
        Key::Escape => match kind {
            CalendarKind::Range { .. } => CalendarKeyOutcome::ResetSelection,
            CalendarKind::Single => CalendarKeyOutcome::Ignore,
        },
        _ => CalendarKeyOutcome::Ignore,
    }
}
