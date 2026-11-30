// The generic JS bridge (row 434 step 3): the one small typed glue layer between Rust and the browser
// APIs Dioxus does not wrap. Generic verbs and a registry of named behaviours, no component logic.
//
// THE SURFACE IS CLOSED. Rust sends closed enums (`EventKind`, `EventField`, `Method`, `Prop`,
// `ObserverKind`, `Behaviour`), and this file maps each through a closed OWN-property table with a
// receiver kind per row (`EVENTS`, `FIELD_GETTERS`, `METHODS`, `PROPS`). There is no `el[method](...)`,
// no `event[field]` and no `target[prop]` keyed by a string from outside: a name that is not in a table
// is an error, never a property read (otherwise `call(window, "setTimeout", ["code"])` would be an eval).
//
//   scope(channel)   owns every listener, observer, behaviour and loop it creates; `dispose()` undoes all
//   listen           a STREAMING listener (window, document, element): named event fields to Rust. It can
//                    never cancel an event, so it is always passive; a frame-rate event (`hot`) is
//                    coalesced to one message per animation frame
//   on               a listener running a JS handler, for `js_listener.rs`'s bespoke scripts
//   call             a closed list of element methods (popover, dialog, scroll, selection...). Pointer capture and
//                    focus are NOT verbs: a call lands after the event's dispatch, too late for either; they are
//                    effects of a named behaviour. There is no `commit` either (it was a frame wait
//                    that does not order anything on desktop)
//   get              a closed list of reads (geometry, computed style, window metrics, active element)
//   set              a `--dx-*` CSS custom property on an element whose style Rust does not own
//   observe          Resize, Intersection and Mutation observers
//   matchMedia       a subscription to a media query
//   sample           per-frame sampling while a condition holds; a field is coalesced (the last value of
//                    the frame) or batched (every event with its own timestamp), flushed per frame or per
//                    event task
//   transaction      several ops in one JS turn (a show and the read of its rects see one DOM state)
//   behaviour        a NAMED behaviour from the registry (`ts/behaviours/<kind>.ts`), see below
//   execute          applies the open levels Rust rendered (`data-dx-level`) in the calling turn, through the one
//                    page executor (`lib/executor.ts`); a session's `executor` command reports the page's own
//                    transitions back, stamped with the owner's nonce
//   serve / pump     the loop a Rust `bridge::Session` runs, and the ordered write channel of a webview
//
// WHERE WORK GOES. An rsx handler decides synchronously on every renderer, so a target inside a Dioxus
// element and an event Dioxus supports is an rsx handler. A window, document or outside target, an
// event Dioxus lacks or the capture phase is a named behaviour. A continuous stream (scroll, resize,
// pointermove, wheel) is `listen` / `observe` / `sample`: never a vdom handler, because on desktop every
// vdom event is a blocking synchronous request and a frame-rate stream would queue behind itself.
//
// BEHAVIOURS. A behaviour's decision is a pure Rust `decide` in the `decision-kernel` crate, called synchronously
// through the kernel (`lib/kernel.ts`) plus this file's thin adapter. Rust
// declares target, event, phase and passivity (`DxDeclared`); the module declares only the closed event
// fields and attribute reads it needs (generated from the Rust input types). The adapter owns the listener: the hub below registers ONE DOM
// listener per (target, type, capture, passive) with a reference count, so a non-passive listener exists
// only while some behaviour needs it. A decision's `prevent` / `stop` are applied only when Rust declared
// the behaviour non-passive; `attrs` are limited to `data-*` / `aria-*`. A kind that cannot decide answers no
// decision and reports `{kernel: "stand-down", kind, reason}` to Rust once per install. Every install carries an epoch
// (a stale install is dropped, an equal one renews) and may carry a lease (the listener removes itself
// when Rust stops renewing: the fail-open path, WCAG 2.1.2). An op that carries an epoch is dropped the
// same way, and its reply echoes it.
//
// The file is a script, not a module: `primitives/src/bridge/transport.rs` evaluates the bundled
// `js/bridge.js` once per page and every verb is then reached as `window.__dxBridge`. All browser
// globals are read through `window`, so a test can run the shipped file against a fake one.
//
// BRIDGE-LATENCY HARNESS (not a desktop model): `window.__dxBridgeDelayFrames = N` defers every message
// through a bridge channel by N animation frames, in both directions, so a spec sees what a slow channel
// does to Rust-side logic on a browser where the eval channel costs a microtask. `"never"` drops every
// message to Rust (the answer that never arrives: a pending state must still end visible); commands from
// Rust still arrive. It does not model desktop's cadence (edits applied in a frame, one render per
// frame): `channelDelay` is the one seam where a "desktop cadence" mode would plug in.
//
// LIFETIMES: a registration on window or document lives until its scope ends (Rust sends the teardown
// over the scope's own channel, never a new eval). A registration on an ELEMENT also ends when the
// element leaves the document, without waiting for Rust (Dioxus has no merged `onunmounted`).

/// <reference path="./types/dioxus.d.ts" />
/// <reference path="./types/bridge.d.ts" />

import { KERNEL_HASH, KERNEL_KINDS } from "./behaviours/behaviours.gen";
import { createExecutor } from "./lib/executor";
import { createKernel } from "./lib/kernel";

type Recv = "w" | "d" | "e" | "we" | "wd" | "de" | "wde";
type Fields = Record<string, unknown>;

type ListenSpec = Extract<DxCommand, { cmd: "listen" }>;
type ObserveSpec = Extract<DxCommand, { cmd: "observe" }>;
type SampleSpec = Extract<DxCommand, { cmd: "sample" }>;
type BehaviourSpec = Extract<DxCommand, { cmd: "behaviour" }>;
type FlightSpec = Extract<DxCommand, { cmd: "flight" }>;

interface Scope extends DxScope {
  listen(spec: Omit<ListenSpec, "cmd">): () => void;
  observe(spec: Omit<ObserveSpec, "cmd">): () => void;
  media(query: string): () => void;
  sample(spec: Omit<SampleSpec, "cmd">): () => void;
  behaviour(spec: Omit<BehaviourSpec, "cmd">): () => void;
  flight(spec: FlightSpec): void;
}

const W = window as any;

/** The message that ends a session or script (`js_listener.rs`'s `TEARDOWN`). */
const TEARDOWN = "__dx_listeners_off__";
/** The events whose non-passive listeners block scrolling: `passive: true` unless the caller says so. */
const BLOCKING: Record<string, 1> = { wheel: 1, mousewheel: 1, touchstart: 1, touchmove: 1, DOMMouseScroll: 1 };

const hasOwn = (table: object, key: string): boolean => Object.prototype.hasOwnProperty.call(table, key);
/** The row of a closed table, own properties only (`"constructor"` and `"__proto__"` are not rows). */
function own<T>(table: Record<string, T>, key: unknown): T | undefined {
  return typeof key === "string" && hasOwn(table, key) ? table[key] : undefined;
}
const norm = (value: unknown): unknown => (value === undefined ? null : value);
const prim = (value: unknown): unknown => {
  const type = typeof value;
  return type === "string" || type === "number" || type === "boolean" ? value : null;
};

// ---------------------------------------------------------------- the closed tables

/**
 * The events the bridge may listen to. `recv` says what it may be listened on: w window, d document,
 * e element. `hot` marks a frame-rate event: `listen` coalesces it to one message per animation frame.
 * Mirrors `bridge/events.rs`'s `EventKind` (a test compares the rows).
 */
const EVENTS: Record<string, { recv: Recv; hot?: 1 }> = {
  "keydown": { recv: "wde" },
  "keyup": { recv: "wde" },
  "beforeinput": { recv: "e" },
  "input": { recv: "e" },
  "change": { recv: "e" },
  "compositionstart": { recv: "e" },
  "compositionend": { recv: "e" },
  "click": { recv: "wde" },
  "dblclick": { recv: "wde" },
  "contextmenu": { recv: "wde" },
  "pointerdown": { recv: "wde" },
  "pointerup": { recv: "wde" },
  "pointermove": { recv: "wde", hot: 1 },
  "pointercancel": { recv: "wde" },
  "mousedown": { recv: "wde" },
  "mouseup": { recv: "wde" },
  "mousemove": { recv: "wde", hot: 1 },
  "touchstart": { recv: "wde" },
  "touchmove": { recv: "wde", hot: 1 },
  "touchend": { recv: "wde" },
  "touchcancel": { recv: "wde" },
  "wheel": { recv: "wde", hot: 1 },
  "scroll": { recv: "wde", hot: 1 },
  "resize": { recv: "w", hot: 1 },
  "focusin": { recv: "wde" },
  "focusout": { recv: "wde" },
  "focus": { recv: "e" },
  "blur": { recv: "e" },
  "dragenter": { recv: "wde" },
  "dragover": { recv: "wde", hot: 1 },
  "dragleave": { recv: "wde" },
  "drop": { recv: "wde" },
  "copy": { recv: "wde" },
  "cut": { recv: "wde" },
  "paste": { recv: "wde" },
  "visibilitychange": { recv: "d" },
  "contentvisibilityautostatechange": { recv: "d" },
  "selectionchange": { recv: "d" },
  "pagehide": { recv: "w" },
  "pageshow": { recv: "w" },
  "online": { recv: "w" },
  "offline": { recv: "w" },
  "hashchange": { recv: "w" },
  "popstate": { recv: "w" },
  "beforetoggle": { recv: "e" },
  "toggle": { recv: "e" },
  "close": { recv: "e" },
  "cancel": { recv: "e" },
  "transitionend": { recv: "e" },
  "animationend": { recv: "e" },
};

/** The event fields the bridge may read, each one getter. Mirrors `bridge/events.rs`'s `EventField`. */
const FIELD_GETTERS: Record<string, (event: any) => unknown> = {
  "type": (e) => prim(e.type),
  "key": (e) => prim(e.key),
  "code": (e) => prim(e.code),
  "shiftKey": (e) => prim(e.shiftKey),
  "ctrlKey": (e) => prim(e.ctrlKey),
  "altKey": (e) => prim(e.altKey),
  "metaKey": (e) => prim(e.metaKey),
  "repeat": (e) => prim(e.repeat),
  "isComposing": (e) => prim(e.isComposing),
  "defaultPrevented": (e) => prim(e.defaultPrevented),
  "clientX": (e) => prim(e.clientX),
  "clientY": (e) => prim(e.clientY),
  "pointerId": (e) => prim(e.pointerId),
  "pointerType": (e) => prim(e.pointerType),
  "button": (e) => prim(e.button),
  "buttons": (e) => prim(e.buttons),
  "deltaX": (e) => prim(e.deltaX),
  "deltaY": (e) => prim(e.deltaY),
  "deltaMode": (e) => prim(e.deltaMode),
  "timeStamp": (e) => prim(e.timeStamp),
  "inputType": (e) => prim(e.inputType),
  "data": (e) => prim(e.data),
  "newState": (e) => prim(e.newState),
  "oldState": (e) => prim(e.oldState),
  "touchCount": (e) => prim(e.touches?.length),
  "target.id": (e) => prim(e.target?.id),
  "target.tagName": (e) => prim(e.target?.tagName),
  "target.value": (e) => prim(e.target?.value),
  "value": (e) => prim(e.target?.value),
  "selectionStart": (e) => prim(e.target?.selectionStart),
  "selectionEnd": (e) => prim(e.target?.selectionEnd),
  "target.scrollTop": (e) => prim(e.target?.scrollTop),
  "target.scrollLeft": (e) => prim(e.target?.scrollLeft),
  "target.innerWidth": (e) => prim(e.target?.innerWidth),
  "target.innerHeight": (e) => prim(e.target?.innerHeight),
  "currentTarget.id": (e) => prim(e.currentTarget?.id),
  "viewport.height": (e) => prim(W.visualViewport?.height),
  "viewport.offsetTop": (e) => prim(W.visualViewport?.offsetTop),
  "viewport.scale": (e) => prim(W.visualViewport?.scale),
  "viewport.innerHeight": (e) => prim(W.innerHeight),
};

/** The window, and its visual viewport: both receive the events a row marks `w`. */
const isWin = (el: any): boolean => el === W || (!!el && el === W.visualViewport);
const isDoc = (el: any): boolean => !!el && el === W.document;
const isEl = (el: any): boolean => !!el && el.nodeType === 1;

/** Whether `el` is a receiver the letters `recv` allow. */
function receives(recv: Recv | "any", el: any): boolean {
  if (recv === "any") return !!el;
  return (recv.includes("w") && isWin(el)) || (recv.includes("d") && isDoc(el)) || (recv.includes("e") && isEl(el));
}

const clampNum = (value: unknown): number | undefined => (typeof value === "number" && isFinite(value) ? value : undefined);
const oneOf = <T extends string>(value: unknown, allowed: readonly T[]): T | undefined =>
  allowed.includes(value as T) ? (value as T) : undefined;

/** A scroll options object rebuilt from its closed members. */
function scrollOptions(raw: any): any {
  const o = raw && typeof raw === "object" ? raw : {};
  const out: any = {};
  const left = clampNum(o.left);
  const top = clampNum(o.top);
  if (left !== undefined) out.left = left;
  if (top !== undefined) out.top = top;
  const behavior = oneOf(o.behavior, ["auto", "instant", "smooth"] as const);
  if (behavior) out.behavior = behavior;
  const block = oneOf(o.block, ["start", "center", "end", "nearest"] as const);
  if (block) out.block = block;
  const inline = oneOf(o.inline, ["start", "center", "end", "nearest"] as const);
  if (inline) out.inline = inline;
  return out;
}

/** The methods Rust may call, each tolerant of the state it is called in. Mirrors `Method` in `bridge/mod.rs`. */
const METHODS: Record<string, { recv: Recv; slots: readonly string[]; run: (el: any, args: any[]) => unknown }> = {
  showPopover: {
    slots: ["open"],
    recv: "e",
    run(el) {
      if (typeof el.showPopover === "function" && !el.matches(":popover-open")) el.showPopover();
    },
  },
  hidePopover: {
    slots: ["open"],
    recv: "e",
    run(el) {
      if (typeof el.hidePopover === "function" && el.matches(":popover-open")) el.hidePopover();
    },
  },
  togglePopover: { slots: ["open"], recv: "e", run: (el) => el.togglePopover() },
  showModal: {
    slots: ["open", "focus"],
    recv: "e",
    run(el) {
      if (!el.open) el.showModal();
    },
  },
  close: {
    slots: ["open", "focus"],
    recv: "e",
    run(el, args) {
      if (el.open) typeof args[0] === "string" ? el.close(args[0]) : el.close();
    },
  },
  blur: { slots: ["focus"], recv: "e", run: (el) => el.blur() },
  scrollIntoView: { slots: ["scroll"], recv: "e", run: (el, args) => el.scrollIntoView(scrollOptions(args[0])) },
  scrollTo: { slots: ["scroll"], recv: "we", run: (el, args) => el.scrollTo(scrollOptions(args[0])) },
  scrollBy: { slots: ["scroll"], recv: "we", run: (el, args) => el.scrollBy(scrollOptions(args[0])) },
  setSelectionRange: {
    slots: ["caret"],
    recv: "e",
    run: (el, args) => el.setSelectionRange(Number(args[0]) | 0, Number(args[1]) | 0),
  },
  select: { slots: ["caret"], recv: "e", run: (el) => el.select() },
};

const describe = (el: any): { id: string; tagName: string } | null =>
  el ? { id: el.id ?? "", tagName: el.tagName ?? "" } : null;

/** A read of one property of the element itself or the window. */
const on = (recv: Recv, get: (typeof PROPS)[string]["get"]) => ({ recv, get });

/** The reads Rust may ask for. Mirrors `Prop` in `bridge/mod.rs`; `style:`, `attr:`, `matches:` and `attrsOf:` take an argument. */
const PROPS: Record<string, { recv: Recv | "any"; get: (el: any) => unknown }> = {
  "offsetWidth": on("e", (el) => el.offsetWidth),
  "offsetHeight": on("e", (el) => el.offsetHeight),
  "offsetTop": on("e", (el) => el.offsetTop),
  "offsetLeft": on("e", (el) => el.offsetLeft),
  "clientWidth": on("e", (el) => el.clientWidth),
  "clientHeight": on("e", (el) => el.clientHeight),
  "clientTop": on("e", (el) => el.clientTop),
  "clientLeft": on("e", (el) => el.clientLeft),
  "scrollWidth": on("e", (el) => el.scrollWidth),
  "scrollHeight": on("e", (el) => el.scrollHeight),
  "scrollTop": on("e", (el) => el.scrollTop),
  "scrollLeft": on("e", (el) => el.scrollLeft),
  "innerWidth": on("w", (el) => el.innerWidth),
  "innerHeight": on("w", (el) => el.innerHeight),
  "scrollX": on("w", (el) => el.scrollX),
  "scrollY": on("w", (el) => el.scrollY),
  "devicePixelRatio": on("w", (el) => el.devicePixelRatio),
  "selectionStart": on("e", (el) => el.selectionStart),
  "selectionEnd": on("e", (el) => el.selectionEnd),
  "value": on("e", (el) => el.value),
  "checked": on("e", (el) => el.checked),
  "defaultValue": on("e", (el) => el.defaultValue),
  "open": { recv: "e", get: (el) => !!el.open },
  "popoverOpen": { recv: "e", get: (el) => !!el.matches && el.matches(":popover-open") },
  "visibilityState": on("d", (el) => el.visibilityState),
  "scrollTimelineSupported": on("w", (el) => el.CSS.supports("animation-timeline: scroll()")),
  "inlinePaddingBottom": on("e", (el) => el.style.paddingBottom),
  "inlineOverflowAnchor": on("e", (el) => el.style.overflowAnchor),
  "checkVisibility": on("e", (el) => (typeof el.checkVisibility === "function" ? el.checkVisibility({ contentVisibilityAuto: true }) : null)),
  "rect": {
    recv: "e",
    get(el) {
      if (!el.getBoundingClientRect) return null;
      const r = el.getBoundingClientRect();
      return { x: r.x, y: r.y, width: r.width, height: r.height, top: r.top, left: r.left, right: r.right, bottom: r.bottom };
    },
  },
  "activeElement": {
    recv: "any",
    get(el) {
      const doc = isDoc(el) ? el : (el.ownerDocument ?? W.document);
      const active = doc.activeElement;
      const out = describe(active) as Fields | null;
      if (out) out.within = isEl(el) && !!el.contains && el.contains(active);
      return out;
    },
  },
  "visualViewport": {
    recv: "any",
    get() {
      const v = W.visualViewport;
      return v
        ? {
            width: v.width,
            height: v.height,
            offsetTop: v.offsetTop,
            offsetLeft: v.offsetLeft,
            pageTop: v.pageTop,
            pageLeft: v.pageLeft,
            scale: v.scale,
          }
        : null;
    },
  },
};

// ---------------------------------------------------------------- the bridge-latency harness

/**
 * How a message is deferred: N animation frames, `"never"`, or a scheduler `(deliver) => void` that calls `deliver`
 * when it decides (the witness harness's completed-paint delay and its order hold). The one seam where another
 * test mode (desktop cadence) plugs in.
 */
type ChannelMode = number | "never" | ((deliver: () => void) => void);
function channelDelay(): ChannelMode {
  const mode = W.__dxBridgeDelayFrames;
  if (mode === "never" || typeof mode === "function") return mode;
  return typeof mode === "number" ? mode | 0 : 0;
}

function afterFrames(n: number, fn: () => void): void {
  if (n <= 0) fn();
  else W.requestAnimationFrame(() => afterFrames(n - 1, fn));
}

/** `deliver` after the mode's delay (`0` runs it now). */
function deferDelivery(n: ChannelMode, deliver: () => void): void {
  if (typeof n === "function") n(deliver);
  else if (n === "never") return;
  else afterFrames(n, deliver);
}

/**
 * `raw` with the harness applied to `send` and `recv`, and counted in `window.__dxBridgeStats` (the first 32 channels
 * keep `sent`, `recv` and `turn`, the last 256 page turns in ms; later ones share the last). A message flagged `stats`
 * is answered with the whole object. A `spin` ms on a message from Rust (or `window.__dxBridgeSpin`) burns that long
 * per message each way. A wrapped channel is returned as it is.
 */
function channel(raw: DioxusChannel): DioxusChannel {
  if ((raw as any).__dxWrapped) return raw;
  const all = (W.__dxBridgeStats ||= { channels: [] });
  const rec = { sent: 0, recv: 0, turn: [] as number[] };
  const st = all.channels.length < 32 ? (all.channels.push(rec), rec) : all.channels[31];
  let spin = +W.__dxBridgeSpin || 0;
  let at = -1;
  let asked: unknown;
  const burn = () => {
    for (const end = W.performance.now() + spin; W.performance.now() < end; );
  };
  return {
    __dxWrapped: true,
    send(message) {
      const out = message as { id?: unknown; stats?: unknown } | null;
      st.sent++;
      if (at >= 0 && st.turn.push(W.performance.now() - at) > 256) st.turn.shift();
      at = -1;
      if (out && asked !== undefined && out.id === asked) {
        out.stats = all;
        asked = undefined;
      }
      if (spin) burn();
      deferDelivery(channelDelay(), () => raw.send(message));
    },
    recv() {
      return raw.recv().then((message) => {
        const got = message as { id?: unknown; stats?: unknown; spin?: unknown } | null;
        if (got?.spin !== undefined) spin = +(got.spin as number) || 0;
        st.recv++;
        at = W.performance.now();
        asked = got?.stats ? got.id : undefined;
        if (spin) burn();
        const n = channelDelay();
        return n === 0 || n === "never" ? message : new Promise((resolve) => deferDelivery(n, () => resolve(message)));
      });
    },
  } as DioxusChannel;
}

// ---------------------------------------------------------------- targets

function resolve(target: DxTargetish): any {
  if (target == null) return null;
  if (typeof target === "string") return W.document.getElementById(target);
  if (typeof (target as EventTarget).addEventListener === "function") return target;
  const spec = target as DxTarget;
  switch (spec.kind) {
    case "window":
      return W;
    case "document":
      return W.document;
    case "id":
      return W.document.getElementById(spec.id);
    case "selector":
      return W.document.querySelector(spec.selector);
    case "active":
      return W.document.activeElement;
    case "visualViewport":
      return W.visualViewport;
    case "scroller":
      return scrollerOf(W.document.getElementById(spec.within));
  }
  return null;
}

/**
 * The nearest vertical scroller between the active element and `root` (exclusive), else `root`. A resolver, like
 * `resolve`'s other targets: which element scrolls is a fact about the rendered page that the adapter reads (the
 * computed `overflow-y` of the ancestors); it decides nothing about a component. Rust takes the element it
 * returns and decides everything else.
 */
function scrollerOf(root: HTMLElement | null): HTMLElement | null {
  for (let el = W.document.activeElement?.parentElement; root && el && el !== root; el = el.parentElement) {
    const overflow = W.getComputedStyle(el).getPropertyValue("overflow-y");
    if (overflow === "auto" || overflow === "scroll" || overflow === "overlay") return el;
  }
  return root;
}

function pickAll(source: any, fields: readonly string[]): Fields {
  const out: Fields = {};
  for (const field of fields) {
    const getter = own(FIELD_GETTERS, field);
    out[field] = getter ? getter(source) : null;
  }
  return out;
}

function checkFields(fields: readonly string[] | undefined): readonly string[] {
  for (const field of fields ?? []) if (!own(FIELD_GETTERS, field)) throw new Error("bridge: no such event field: " + field);
  return fields ?? [];
}

function checkEvent(event: unknown, el: any): { recv: Recv; hot?: 1 } {
  const row = own(EVENTS, event);
  if (!row) throw new Error("bridge: no such event: " + String(event));
  if (!receives(row.recv, el)) throw new Error("bridge: " + String(event) + " cannot be listened on this target");
  return row;
}

// ---------------------------------------------------------------- the resize dispatcher

type ResizeBox = "content-box" | "border-box" | "device-pixel-content-box";
type ResizeSub = { fn: (entry: ResizeObserverEntry) => void; seen: string };
type ResizeGroup = { ro: ResizeObserver; subs: Map<Element, Set<ResizeSub>> };
const resizeGroups = new Map<string, ResizeGroup>();

const sizeSignature = (e: ResizeObserverEntry): string => {
  const box = e.borderBoxSize?.[0];
  return [e.contentRect.width, e.contentRect.height, box ? box.inlineSize : 0, box ? box.blockSize : 0].join();
};

/**
 * The ONE ResizeObserver per box option, shared by every consumer, so the order of deliveries within a frame is
 * the order of registration and a reader that samples after the frame (the witness harness's post-paint read)
 * sees every consumer's write. A consumer is delivered the element's size when it registers and whenever the
 * size changes, never twice for one size (a second consumer re-observes the element, which redelivers it).
 */
function observeResize(el: Element, box: ResizeBox | undefined, fn: (entry: ResizeObserverEntry) => void): () => void {
  const key = box ?? "";
  let group = resizeGroups.get(key);
  if (!group) {
    const subs = new Map<Element, Set<ResizeSub>>();
    const ro: ResizeObserver = new W.ResizeObserver((entries: ResizeObserverEntry[]) => {
      for (const entry of entries) {
        const size = sizeSignature(entry);
        for (const sub of [...(subs.get(entry.target) ?? [])]) {
          if (sub.seen === size) continue;
          sub.seen = size;
          sub.fn(entry);
        }
      }
    });
    resizeGroups.set(key, (group = { ro, subs }));
  }
  const { ro, subs } = group;
  const sub: ResizeSub = { fn, seen: "" };
  const own = subs.get(el);
  if (own) {
    own.add(sub);
    ro.unobserve(el);
  } else subs.set(el, new Set([sub]));
  ro.observe(el, box ? { box } : undefined);
  return () => {
    const set = subs.get(el);
    if (!set?.delete(sub)) return;
    if (!set.size) {
      subs.delete(el);
      ro.unobserve(el);
    }
    if (!subs.size) {
      ro.disconnect();
      resizeGroups.delete(key);
    }
  };
}

// ---------------------------------------------------------------- epochs

const seenEpochs = new WeakMap<object, Map<string, number>>();

/** True when an epoch newer than `epoch` has already been seen on `el` for its key; otherwise records it. */
function stale(el: object | null, epoch: DxEpoch | null | undefined): boolean {
  if (!epoch || !el) return false;
  let seen = seenEpochs.get(el);
  if (!seen) seenEpochs.set(el, (seen = new Map()));
  const last = seen.get(epoch.key);
  if (last !== undefined && epoch.n < last) return true;
  seen.set(epoch.key, epoch.n);
  return false;
}

// ---------------------------------------------------------------- the inbound sequence and the slot fence

/**
 * The page-minted sequence number: every frame a scope sends to Rust takes the next one, so Rust learns the page's
 * order across the evals of one webview. A page-caused transition of a slot takes one too (`transitioned`), and the
 * slot's fence is that number: a Rust write that carries `basedOn` below it was decided before Rust saw the
 * transition and is dropped. A Rust-caused write mints nothing.
 */
let pageSeq = 0;
/** The webview's one inbound channel, once its eval runs; frames minted before that wait here, in order. */
let inboundChannel: DioxusChannel | null = null;
const heldFrames: unknown[] = [];
const fences = new WeakMap<object, Map<string, number>>();

/** The slot's holder: focus is one document-wide slot, every other slot belongs to its element. */
const holder = (el: object, slot: string): object => (slot === "focus" ? W.document : el);

/** True when `basedOn` is older than the last page transition of `slot` on `el`. */
function fenced(el: object, slot: string, basedOn: number | undefined): boolean {
  return basedOn !== undefined && basedOn < (fences.get(holder(el, slot))?.get(slot) ?? 0);
}

/** Above zero while a Rust-caused write runs: a transition the platform reports inside it is Rust's own. */
let rustCaused = 0;
function asRust<T>(run: () => T): T {
  rustCaused++;
  try {
    return run();
  } finally {
    rustCaused--;
  }
}

/** Mints the number of a transition of `slot` on `el`. A page-caused one fences the slot; a Rust-caused one is reported (`c`) and fences nothing. */
function transition(el: object, slot: string, send: (frame: { seq: number }) => void): void {
  const seq = ++pageSeq;
  if (rustCaused) return send({ seq, t: slot, c: 1 } as { seq: number });
  const h = holder(el, slot);
  let slots = fences.get(h);
  if (!slots) fences.set(h, (slots = new Map()));
  slots.set(slot, seq);
  send({ seq, t: slot } as { seq: number });
}

/** Sends a frame on the webview's inbound channel, held (at most 256) until its eval runs. */
function toRust(frame: unknown): void {
  if (inboundChannel) inboundChannel.send(frame);
  else if (heldFrames.length < 256) heldFrames.push(frame);
}

// ---------------------------------------------------------------- call, get, set

function call(target: DxTargetish, method: string, args: unknown[] = [], epoch?: DxEpoch | null, basedOn?: number): unknown {
  const row = own(METHODS, method);
  if (!row) throw new Error("bridge.call: no such method: " + method);
  const el = resolve(target);
  if (!el) return null;
  if (!receives(row.recv, el)) throw new Error("bridge.call: " + method + " needs an element");
  if (stale(el, epoch) || row.slots.some((slot) => fenced(el, slot, basedOn))) return STALE;
  return norm(asRust(() => row.run(el, args)));
}

/** The sentinel a dropped (stale) op returns. */
const STALE = Symbol("stale");

function read(el: any, prop: string): unknown {
  if (!el) return null;
  if (prop.startsWith("style:")) return isEl(el) ? W.getComputedStyle(el).getPropertyValue(prop.slice(6)) : null;
  if (prop.startsWith("attr:")) return isEl(el) ? el.getAttribute(prop.slice(5)) : null;
  if (prop.startsWith("matches:")) return isEl(el) && !!el.matches && el.matches(prop.slice(8));
  if (prop.startsWith("attrsOf:") && el.querySelectorAll) return Array.from(el.querySelectorAll(prop.slice(prop.indexOf(" ") + 1)), (n: Element) => n.getAttribute(prop.slice(8, prop.indexOf(" "))));
  const row = own(PROPS, prop);
  if (!row || !receives(row.recv, el)) return null;
  return norm(row.get(el));
}

function get(target: DxTargetish, props: string[]): Fields {
  const el = resolve(target);
  const out: Fields = {};
  for (const prop of props) out[prop] = read(el, prop);
  return out;
}

/** Writes (or, with `null`, removes) the CSS custom property `name` on an element whose style Rust does not own. */
function set(target: DxTargetish, name: string, value: string | null, epoch?: DxEpoch | null): unknown {
  if (!name.startsWith("--dx-")) throw new Error("bridge.set: only the theme's custom properties (--dx-name): " + name);
  const el = resolve(target);
  if (!isEl(el) || !el.style) return null;
  if (stale(el, epoch)) return STALE;
  if (value === null) el.style.removeProperty(name);
  else el.style.setProperty(name, value);
  return null;
}

/**
 * The page-written slots Rust may write on an element whose attributes and inline style it does not own:
 * `data-dx-*` attributes and two inline styles. A name outside the table is an error. `null` removes.
 * Mirrors `Slot` in `bridge/mod.rs`.
 */
const WRITES: Record<string, { run: (el: HTMLElement, value: string | null) => void }> = {
  "data-dx-keyboard": { run: (el, value) => (value === null ? el.removeAttribute("data-dx-keyboard") : el.setAttribute("data-dx-keyboard", value)) },
  "data-dx-keyboard-slack": { run: (el, value) => (value === null ? el.removeAttribute("data-dx-keyboard-slack") : el.setAttribute("data-dx-keyboard-slack", value)) },
  "padding-bottom": { run: (el, value) => el.style.setProperty("padding-bottom", value ?? "") },
  "overflow-anchor": { run: (el, value) => el.style.setProperty("overflow-anchor", value ?? "") },
};

function write(target: DxTargetish, slot: string, value: string | null, epoch?: DxEpoch | null, basedOn?: number): unknown {
  const row = own(WRITES, slot);
  if (!row) throw new Error("bridge.write: no such slot: " + slot);
  const el = resolve(target);
  if (!isEl(el)) return null;
  if (stale(el, epoch) || fenced(el, slot, basedOn)) return STALE;
  asRust(() => row.run(el, value));
  return null;
}

// ---------------------------------------------------------------- transaction

/** Runs `ops` in order, all in the caller's JS turn (so a show and the read of its rects see one DOM state). */
function transaction(ops: DxOp[]): DxOpResult[] {
  const out: DxOpResult[] = [];
  for (const op of ops) {
    try {
      let result: DxOpResult;
      switch (op.op) {
        case "call": {
          const value = call(op.target, op.method, op.args, op.epoch, op.basedOn);
          result = value === STALE ? { ok: null, dropped: true } : { ok: value };
          break;
        }
        case "get": {
          const el = resolve(op.target);
          result = stale(el, op.epoch) ? { ok: null, dropped: true } : { ok: get(el, op.props) };
          break;
        }
        case "set": {
          const value = set(op.target, op.name, op.value, op.epoch);
          result = value === STALE ? { ok: null, dropped: true } : { ok: null };
          break;
        }
        case "write": {
          const value = write(op.target, op.slot, op.value, op.epoch, op.basedOn);
          result = value === STALE ? { ok: null, dropped: true } : { ok: null };
          break;
        }
        default:
          throw new Error("no such op: " + String((op as { op?: unknown }).op));
      }
      const epoch = "epoch" in op ? op.epoch : null;
      if (epoch && "ok" in result) result.epoch = epoch;
      out.push(result);
    } catch (error) {
      out.push({ err: String(error) });
    }
  }
  return out;
}

// ---------------------------------------------------------------- the listener registry

/** Registrations on an element, ended by `sweep` when the element leaves the document. */
const elementRegs = new Set<{ el: any; off: () => void }>();
// SEAM (row 434 step 3.0b): the command reconciler would share this one observer and registry.
let pageObserver: { disconnect(): void } | null = null;

/** A batch that removed no node ends no registration. */
function sweep(batch: MutationRecord[]): void {
  if (batch.some((r) => r.removedNodes.length))
    for (const reg of [...elementRegs]) if (!reg.el.isConnected) reg.off();
}

/**
 * Ties `off` to the element's life: one page-wide `MutationObserver`, created with the first such
 * registration and disconnected with the last, ends every registration whose element left the
 * document. An element that is not in the document yet is not tracked. Returns the untracking function.
 */
function watchElement(el: any, off: () => void): () => void {
  if (!isEl(el) || !el.isConnected) return () => {};
  const reg = { el, off };
  elementRegs.add(reg);
  if (!pageObserver) {
    const mo = new W.MutationObserver(sweep);
    mo.observe(W.document.documentElement, { childList: true, subtree: true });
    pageObserver = mo;
  }
  return () => {
    elementRegs.delete(reg);
    if (!elementRegs.size && pageObserver) {
      pageObserver.disconnect();
      pageObserver = null;
    }
  };
}

type OnOptions = { capture?: boolean; passive?: boolean; once?: boolean };

/**
 * Registers `handler` on `target` and returns its `off`. The one place a listener is added: the
 * registration is recorded in `window.__dxJsListeners.live` while it is live, the scroll-blocking
 * events default to passive, and a `{ once: true }` registration forgets itself when it fires.
 * `ended` runs once when the registration ends, however it ends.
 */
function bareOn(
  target: any,
  type: string,
  handler: (event: any) => void,
  options?: boolean | OnOptions,
  track?: (off: () => void) => void,
  ended?: () => void,
): () => void {
  const el = resolve(target);
  if (!el) return () => {};
  const o: OnOptions = typeof options === "boolean" ? { capture: options } : Object.assign({}, options);
  if (o.passive === undefined && BLOCKING[type]) o.passive = true;
  const reg = (W.__dxJsListeners = W.__dxJsListeners || { n: 0, live: new Map() });
  const id = ++reg.n;
  let live = true;
  let unwatch = () => {};
  const off = () => {
    if (!live) return;
    live = false;
    el.removeEventListener(type, h, o);
    reg.live.delete(id);
    unwatch();
    ended?.();
  };
  const h = o.once
    ? (event: any) => {
        off();
        return handler(event);
      }
    : handler;
  // listener-ok: the bridge's own registration -- the removal is the returned `off`, owned by the scope
  el.addEventListener(type, h, o);
  reg.live.set(id, type);
  unwatch = watchElement(el, off);
  track?.(off);
  return off;
}

// ---------------------------------------------------------------- the listener hub

type HubEntry = { handlers: Set<(event: any) => void>; off: () => void };
const hubs = new WeakMap<object, Map<string, HubEntry>>();

/**
 * Adds `handler` to the ONE DOM listener for (`el`, `type`, `capture`, `passive`), creating it with the
 * first handler and removing it with the last: a non-passive listener lives only while a behaviour
 * needs it. Returns the removal of this handler.
 */
function hubAdd(el: any, type: string, capture: boolean, passive: boolean, handler: (event: any) => void): () => void {
  let map = hubs.get(el);
  if (!map) hubs.set(el, (map = new Map()));
  const key = type + "|" + (capture ? 1 : 0) + "|" + (passive ? 1 : 0);
  let entry = map.get(key);
  if (!entry) {
    const handlers = new Set<(event: any) => void>();
    const made: HubEntry = { handlers, off: () => {} };
    const slots = map;
    made.off = bareOn(
      el,
      type,
      (event) => {
        for (const h of [...handlers]) h(event);
      },
      { capture, passive },
      undefined,
      () => {
        if (slots.get(key) === made) slots.delete(key);
        handlers.clear();
      },
    );
    map.set(key, made);
    entry = made;
  }
  const mine = entry;
  mine.handlers.add(handler);
  return () => {
    mine.handlers.delete(handler);
    if (!mine.handlers.size) mine.off();
  };
}

// ---------------------------------------------------------------- behaviours

/** The behaviour modules loaded in this page, by kind (a null-prototype table: own keys only). */
const behaviours: Record<string, DxBehaviourImpl<any>> = Object.create(null);

function register(kind: string, impl: DxBehaviourImpl<any>): void {
  if (typeof kind !== "string" || !impl || typeof impl.decide !== "function") throw new Error("bridge.register: bad behaviour");
  checkFields(impl.fields);
  behaviours[kind] = impl;
}

type Installed = { n: number; off: () => void; renew: () => void };
const installed = new WeakMap<object, Map<string, Installed>>();
const warned = new Set<string>();
const warnOnce = (key: string, message: string) => {
  if (warned.has(key)) return;
  warned.add(key);
  console.warn("dx bridge:", message);
};

/** The wasm module holding each behaviour's Rust `decide`, loaded by the transport's first eval. */
const kernel = createKernel({ own, warnOnce, rows: KERNEL_KINDS, hash: KERNEL_HASH });

/** What a decision may set: `data-*` and `aria-*` only. */
const ATTR_OK = /^(data|aria)-[a-z0-9-]+$/;

// ---------------------------------------------------------------- the apply table

/** `{ site, effect }` while the adapter applies a decision's effect; read through `window.__dxApplying`, set by nothing else. */
let applying: Readonly<{ site: string; effect: string }> | null = null;

/**
 * The adapter's own writes, one row per effect a decision can carry (`send` and `remember` write no page state and
 * are not rows). Every write goes through `applyEffect`, which names the site and the effect while it runs, so the witness
 * harness can drop or delay exactly that call and no other.
 */
type Effect = "prevent" | "stop" | "attrs" | "slot" | "show" | "hide";
type EffectRow = (target: Event | Element, name: string, value: unknown) => void;
/**
 * The owners of the native slots a decision may write (its `slots` list), one row per slot; `effect` is the name the
 * apply marker gives the write (the witness harness's effect names). Focus is one document-wide slot: the owner always
 * passes `preventScroll`, so one focus write lands on the focus slot and never on a scroller. The write is Rust's own,
 * so the focus it causes is reported with its cause and fences nothing. The value owner replaces a range of a text
 * control's value through the `value` setter, puts the caret where the decision says and, when it asks, dispatches the
 * `input` event the browser would have: a decision is made and applied inside one dispatch, so no later page transition
 * can make it stale, and a decision made during composition is not written (the kernel drops it).
 */
const SLOT_OWNERS: Record<string, { effect: string; run: (host: HTMLElement, arg: unknown) => void }> = {
  focus: { effect: "focus", run: (host) => asRust(() => host.focus({ preventScroll: true })) },
  value: {
    effect: "setValue",
    run: (host, arg) =>
      asRust(() => {
        const w = arg as { from: number; to: number; text: string; caret: number; input: boolean };
        const el = host as HTMLInputElement;
        el.value = el.value.slice(0, w.from) + w.text + el.value.slice(w.to);
        el.setSelectionRange(w.caret, w.caret);
        if (w.input) el.dispatchEvent(new Event("input", { bubbles: true }));
      }),
  },
};

const APPLY: Readonly<Record<Effect, EffectRow>> = Object.freeze({
  prevent: (event) => (event as Event).preventDefault(),
  stop: (event) => (event as Event).stopPropagation(),
  attrs: (host, name, value) => (host as Element).setAttribute(name, value as string),
  slot: (host, name, arg) => own(SLOT_OWNERS, name)?.run(host as HTMLElement, arg),
  // the page executor's writes (`lib/executor.ts`): the one show and the one hide of a registered element
  show: (host) => (host as HTMLElement).showPopover(),
  hide: (host) => (host as HTMLElement).hidePopover(),
});

function applyEffect(site: string, effect: Effect, target: Event | Element, name = "", value: unknown = ""): void {
  const outer = applying;
  applying = Object.freeze({ site, effect: (effect === "slot" && own(SLOT_OWNERS, name)?.effect) || effect });
  try {
    own(APPLY, effect)?.(target, name, value);
  } finally {
    applying = outer;
  }
}

function installBehaviour(sc: Scope, spec: Omit<BehaviourSpec, "cmd">): () => void {
  const el = resolve(spec.target);
  const b = spec.behaviour;
  const d = spec.declared;
  if (!el) return () => {};
  const impl = own(behaviours, b.kind);
  if (!impl) throw new Error("bridge.behaviour: not loaded: " + String(b.kind));
  const want = d.target === "window" ? "w" : d.target === "document" ? "d" : "e";
  if (!receives(want, el)) throw new Error("bridge.behaviour: " + b.kind + " declared " + d.target + " but the target is not");
  checkEvent(d.event, el);
  // a capture listener runs before anything has decided, so `defaultPrevented` there is always false
  if (d.capture && impl.fields.includes("defaultPrevented")) {
    throw new Error("bridge.behaviour: " + b.kind + " reads defaultPrevented, which only a bubble-phase behaviour may");
  }
  const key = spec.epoch ? spec.epoch.key : "behaviour:" + b.kind;
  let slots = installed.get(el);
  if (!slots) installed.set(el, (slots = new Map()));
  const current = slots.get(key);
  const n = spec.epoch ? spec.epoch.n : current ? current.n + 1 : 0;
  if (spec.epoch && stale(el, spec.epoch)) return () => {};
  if (current) {
    if (current.n === n && spec.epoch) {
      current.renew();
      return current.off;
    }
    current.off();
  }
  const host = isEl(el) ? el : null;
  // the name an install gives its site, which its kind stands in for until it names one
  const site = typeof b.site === "string" ? b.site : b.kind;
  // per-install state a behaviour carries between events (a gesture's origin, a counter): it lives and
  // dies with the install, so a re-install, a lease expiry and an element disconnect all start clean
  let memory: Record<string, unknown> = {};
  // a stand-down is reported to Rust once per install (it tears the install down or resyncs it)
  let reported = false;
  const handler = (event: any) => {
    const fields = pickAll(event, impl.fields);
    const state: Record<string, string | null> = {};
    for (const name of impl.reads ?? []) state[name] = host ? host.getAttribute(name) : null;
    let decision: DxDecision;
    try {
      decision = impl.decide(b, fields, state, memory) ?? {};
    } catch (error) {
      // a behaviour that throws does nothing: the event goes on as if it were not installed
      if ((error as DxKernelStandDown)?.kernel === "stand-down") {
        if (!reported) sc.send(error);
        reported = true;
        return;
      }
      warnOnce("throw:" + b.kind, b.kind + " threw: " + String(error));
      return;
    }
    if (decision.prevent || decision.stop) {
      if (d.passive) warnOnce("passive:" + b.kind, b.kind + " asked to cancel an event Rust declared passive");
      else {
        if (decision.prevent) applyEffect(site, "prevent", event);
        // desktop never forwards stopPropagation and a window-level stop would starve Rust's own handlers:
        // only an element-level capture behaviour may stop
        if (decision.stop) {
          if (d.capture && d.target === "element") applyEffect(site, "stop", event);
          else warnOnce("stop:" + b.kind, b.kind + " may stop propagation only at an element in the capture phase");
        }
      }
    }
    if (decision.remember) memory = { ...memory, ...decision.remember };
    if (decision.attrs && host) {
      for (const name of Object.keys(decision.attrs)) {
        if (ATTR_OK.test(name)) {
          applyEffect(site, "attrs", host, name, decision.attrs[name]);
          if (own(WRITES, name)) sc.transitioned(host, name);
        }
        else warnOnce("attr:" + b.kind + name, b.kind + " may not set " + name);
      }
    }
    if (decision.slots && host) {
      for (const [name, arg] of Object.entries(decision.slots)) {
        if (own(SLOT_OWNERS, name)) applyEffect(site, "slot", host, name, arg);
        else warnOnce("slot:" + b.kind + name, b.kind + " may not write the slot " + name);
      }
    }
    if (decision.send !== undefined) sc.send(decision.send);
  };
  const removeHandler = hubAdd(el, d.event, !!d.capture, !!d.passive, handler);
  let timer = 0;
  let unwatch = () => {};
  const entry: Installed = {
    n,
    off() {
      if (timer) W.clearTimeout(timer);
      timer = 0;
      unwatch();
      memory = {};
      removeHandler();
      if (slots.get(key) === entry) slots.delete(key);
    },
    renew() {
      if (!d.leaseMs) return;
      if (timer) W.clearTimeout(timer);
      timer = W.setTimeout(entry.off, d.leaseMs);
    },
  };
  slots.set(key, entry);
  // a behaviour tears down when its element leaves the document (window and document targets never do)
  if (host) unwatch = watchElement(host, entry.off);
  entry.renew();
  sc.cleanup(entry.off);
  return entry.off;
}

// ---------------------------------------------------------------- publish

/**
 * The `publish` option of `listen`: each row copies one event field into a `--dx-` custom
 * property of the observed element, in the page, at the moment it is observed. It is transport: a measured value
 * and a unit go to a variable, with no branch on any component state, and nothing crosses to Rust for it.
 */
function publish(el: HTMLElement, rows: DxPublish[] | undefined, read: (field: string) => unknown): void {
  for (const row of rows ?? []) {
    const value = read(row.field);
    if (typeof value === "number") set(el, row.var, value + (oneOf(row.unit, ["px"] as const) ?? ""));
  }
}

// ---------------------------------------------------------------- scope

/** A flight's `view-transition-name` (one view transition runs per document, so one name is unique) and its class, the
 * dialog's look (`dialog/style.css`). */
const name = (el: HTMLElement | null, on: boolean): void => {
  if (!el?.style) return;
  for (const [p, v] of [["view-transition-name", "dx-flight"], ["view-transition-class", "dx-dialog-flight"]]) {
    if (on) el.style.setProperty(p, v);
    else el.style.removeProperty(p);
  }
};
/** An element in the document whose box meets the viewport. */
function onScreen(el: HTMLElement | null): el is HTMLElement {
  if (!el || !isEl(el) || !el.isConnected) return false;
  const r = el.getBoundingClientRect();
  return r.width > 0 && r.height > 0 && r.bottom > 0 && r.right > 0 && r.top < W.innerHeight && r.left < W.innerWidth;
}

function scope(raw?: DioxusChannel): Scope {
  const offs: (() => void)[] = [];
  let done = false;
  const ch = raw ? channel(raw) : null;
  let sub: number | undefined;
  /** A scope that took its `sub` id sends on the webview's inbound channel, so a frame outlives the scope's eval. */
  const emit = (frame: { seq: number }) => {
    if (sub === undefined) ch!.send(frame);
    else toRust({ ...frame, sub });
  };
  const send = (message: unknown) => {
    if (ch && !done) emit({ seq: ++pageSeq, m: message } as { seq: number });
  };
  const transitioned = (el: object, slot: string) => {
    if (ch && !done) transition(el, slot, emit);
  };
  const cleanup = (fn: () => void) => {
    if (done) fn();
    else offs.push(fn);
  };
  // A flight (`flight.rs`, row 546): its transition, the resolver of its update callback, the named target, the reverse.
  let vt: { ready: Promise<void>; finished: Promise<void> } | null = null;
  let release: (() => void) | null = null;
  let landed: HTMLElement | null = null;
  let back = false;
  let ready = false;
  let turned = false;
  const turn = () => {
    if (turned) return;
    turned = true;
    for (const a of W.document.getAnimations()) if (String(a.effect?.pseudoElement).startsWith("::view-transition")) a.reverse();
  };
  // a torn-down session never keeps the screen frozen
  offs.push(() => release?.());
  const on: Scope["on"] = (target, type, handler, options) => {
    if (done) return () => {};
    return bareOn(target, type, handler, options, (off) => offs.push(off));
  };
  const s: Scope = {
    channel: ch as DioxusChannel,
    on,
    cleanup,
    send,
    transitioned,
    dispose() {
      done = true;
      for (let i = offs.length - 1; i >= 0; i--) {
        try {
          offs[i]();
        } catch {
          // one failing teardown must not keep the others from running
        }
      }
      offs.length = 0;
    },
    listen(spec) {
      const el = resolve(spec.target);
      if (!el || done) return () => {};
      const row = checkEvent(spec.event, el);
      const fields = checkFields(spec.fields);
      const rows = spec.options?.publish;
      // a listener that publishes and names no field has nothing to say to Rust
      const emit = (message: Fields) => (rows?.length && !fields.length ? undefined : send(message));
      let pending: { message: Fields; event: unknown } | null = null;
      let frame = 0;
      const flushPending = () => {
        frame = 0;
        const held = pending;
        pending = null;
        if (!held) return;
        publish(el, rows, (field) => own(FIELD_GETTERS, field)?.(held.event));
        emit(held.message);
      };
      // a streaming listener cannot cancel an event: always passive
      const off = on(
        el,
        spec.event,
        (event) => {
          const message = pickAll(event, fields);
          if (!row.hot) {
            publish(el, rows, (field) => own(FIELD_GETTERS, field)?.(event));
            return emit(message);
          }
          pending = { message, event };
          if (!frame) frame = W.requestAnimationFrame(flushPending);
        },
        { capture: !!spec.options?.capture, passive: true, once: !!spec.options?.once },
      );
      if (row.hot) offs.push(() => frame && W.cancelAnimationFrame(frame));
      if (spec.initial) {
        const first = { type: "initial", target: el, currentTarget: el };
        publish(el, rows, (field) => own(FIELD_GETTERS, field)?.(first));
        emit(pickAll(first, fields));
      }
      return off;
    },
    observe(spec) {
      const el = resolve(spec.target);
      if (!isEl(el) || done) return () => {};
      let observer: { disconnect(): void };
      switch (spec.kind) {
        case "resize": {
          const boxOption = oneOf(spec.options?.box, ["content-box", "border-box", "device-pixel-content-box"] as const);
          const stop = observeResize(el, boxOption, (e) => {
            const box = e.borderBoxSize?.[0];
            send({
              width: e.contentRect.width,
              height: e.contentRect.height,
              borderWidth: box ? box.inlineSize : e.contentRect.width,
              borderHeight: box ? box.blockSize : e.contentRect.height,
            });
          });
          observer = { disconnect: stop };
          break;
        }
        case "intersection": {
          const o = (spec.options ?? {}) as { root?: DxTargetish; rootMargin?: string; threshold?: number | number[] };
          const io = new W.IntersectionObserver(
            (entries: IntersectionObserverEntry[]) => {
              const e = entries[entries.length - 1];
              const r = e.boundingClientRect;
              send({
                isIntersecting: e.isIntersecting,
                ratio: e.intersectionRatio,
                top: r.top,
                left: r.left,
                width: r.width,
                height: r.height,
                intersectionHeight: e.intersectionRect.height,
                rootHeight: e.rootBounds ? e.rootBounds.height : W.innerHeight,
              });
            },
            { root: o.root == null ? null : resolve(o.root), rootMargin: o.rootMargin, threshold: o.threshold },
          );
          io.observe(el);
          observer = io;
          break;
        }
        case "mutation": {
          const mo = new W.MutationObserver((records: MutationRecord[]) => {
            const attributes: string[] = [];
            let added = 0;
            let removed = 0;
            for (const r of records) {
              if (r.attributeName && !attributes.includes(r.attributeName)) attributes.push(r.attributeName);
              added += r.addedNodes.length;
              removed += r.removedNodes.length;
            }
            send({ count: records.length, attributes, added, removed });
          });
          const o = (spec.options ?? {}) as MutationObserverInit;
          mo.observe(el, {
            attributes: o.attributes,
            attributeFilter: o.attributeFilter,
            childList: o.childList,
            subtree: o.subtree,
            characterData: o.characterData,
            ...(Object.keys(o).length ? {} : { attributes: true, childList: true, subtree: true }),
          });
          observer = mo;
          break;
        }
        default:
          throw new Error("bridge.observe: no such observer: " + String((spec as { kind: unknown }).kind));
      }
      const off = () => observer.disconnect();
      offs.push(off);
      return off;
    },
    media(query) {
      if (done) return () => {};
      const mql = W.matchMedia(query);
      send({ matches: mql.matches });
      return on(mql, "change", (event) => send({ matches: event.matches }), { passive: true });
    },
    sample(spec) {
      const el = resolve(spec.target);
      if (!el || done) return () => {};
      const started = W.performance.now();
      const onlyChanged = spec.onlyChanged !== false;
      const reads: string[] = [];
      type Batch = { name: string; entries: Fields[]; task: boolean; queued: boolean };
      const batches: Batch[] = [];
      const stops: (() => void)[] = [];
      let live = true;
      for (const f of spec.fields) {
        if (typeof f === "string") reads.push(f);
        else if (f.mode === "batched") {
          checkEvent(f.event, el);
          const pickFields = checkFields(f.pick);
          const batch: Batch = { name: f.name, entries: [], task: f.flush === "task", queued: false };
          batches.push(batch);
          stops.push(
            on(
              el,
              f.event,
              (event) => {
                batch.entries.push({ timeStamp: event.timeStamp, ...pickAll(event, pickFields) });
                if (!batch.task || batch.queued) return;
                // flush per event task: the entries of this task go out in a microtask, not at the frame's end
                batch.queued = true;
                W.queueMicrotask(() => {
                  batch.queued = false;
                  if (!live || !batch.entries.length) return;
                  const message: Fields = {};
                  message[batch.name] = batch.entries.splice(0, batch.entries.length);
                  send(message);
                });
              },
              { capture: !!f.capture, passive: true },
            ),
          );
        } else reads.push(f.name);
      }
      const framed = batches.filter((b) => !b.task);
      let frames = 0;
      // a sample with no coalesced field has nothing to report until an event arrives
      let last = reads.length ? "" : "{}";
      let frame = 0;
      const holds = (): boolean => {
        const until = spec.until;
        switch (until.kind) {
          case "forever":
            return true;
          case "frames":
            return frames < until.n;
          case "ms":
            return W.performance.now() - started < until.ms;
          case "attr":
            return until.value === undefined
              ? el.hasAttribute(until.name)
              : el.getAttribute(until.name) === until.value;
        }
        return false;
      };
      const end = () => {
        live = false;
        if (frame) W.cancelAnimationFrame(frame);
        for (const stop of stops) stop();
      };
      const tick = () => {
        frame = 0;
        if (!live) return;
        const going = holds();
        const sample: Fields = {};
        for (const field of reads) sample[field] = read(el, field);
        const text = JSON.stringify(sample);
        const events = framed.some((b) => b.entries.length > 0);
        // every frame-flushed batched field is always present in a message (an empty array when it saw nothing)
        for (const b of framed) sample[b.name] = b.entries.splice(0, b.entries.length);
        if (!onlyChanged || text !== last || events || !going) {
          last = text;
          send(going ? sample : Object.assign(sample, { $done: true }));
        }
        frames += 1;
        if (going) frame = W.requestAnimationFrame(tick);
        else end();
      };
      frame = W.requestAnimationFrame(tick);
      offs.push(end);
      return end;
    },
    behaviour(spec) {
      return done ? () => {} : installBehaviour(s, spec);
    },
    flight(spec) {
      const d = W.document;
      if (spec.op === "land") {
        // once its images are decoded (so it has its box), the target takes the name and the update callback resolves
        const to: HTMLElement | null = resolve(spec.to);
        const images: HTMLImageElement[] = to ? Array.from(to.querySelectorAll("img")) : [];
        Promise.all(images.map((img) => img.decode().catch(() => {}))).then(() => {
          if (!release) return;
          if (onScreen(to)) name((landed = to), true);
          release();
        });
      } else if (spec.op === "reverse") {
        // the pseudo-elements' animations reverse once they exist
        back = true;
        if (release) release();
        else if (ready) turn();
      } else {
        const from = resolve(spec.from);
        if (
          vt || done || typeof d.startViewTransition !== "function" ||
          W.matchMedia("(prefers-reduced-motion: reduce)").matches ||
          !onScreen(from) || (spec.to != null && !onScreen(resolve(spec.to)))
        ) return send({ flight: "plain" });
        // the source is named for the first capture; the page stays as it is until `land`
        name(from, true);
        back = ready = turned = false;
        const t = (vt = d.startViewTransition(() => new Promise<void>((resolveUpdate) => {
          name(from, false);
          const bound = W.setTimeout(() => release?.(), spec.boundMs);
          release = () => {
            W.clearTimeout(bound);
            release = null;
            resolveUpdate();
          };
          send({ flight: "captured" });
        })));
        t.ready.then(() => {
          ready = true;
          if (back) turn();
        }, () => {});
        t.finished.finally(() => {
          name(landed, false);
          landed = vt = release = null;
          send({ flight: "finished" });
        });
      }
    },
    run(command) {
      try {
        switch (command.cmd) {
          case "listen":
            s.listen(command);
            break;
          case "observe":
            s.observe(command);
            break;
          case "media":
            s.media(command.query);
            break;
          case "sample":
            s.sample(command);
            break;
          case "behaviour":
            s.behaviour(command);
            break;
          case "flight":
            s.flight(command);
            break;
          case "sub":
            sub = command.id;
            break;
          case "executor":
            executor?.watch(s, command);
            break;
        }
      } catch (error) {
        // a bad command is Rust's bug: say so in the console, keep serving the rest
        console.warn("dx bridge:", String(error));
      }
    },
  };
  return s;
}

/**
 * The loop of a Rust `bridge::Session`: the first message is the array of setup commands (later
 * arrays add more or renew), the `TEARDOWN` string ends it, and everything registered is undone either way.
 */
async function serve(raw: DioxusChannel): Promise<void> {
  const s = scope(raw);
  try {
    for (;;) {
      const message = await s.channel.recv();
      if (message === TEARDOWN) break;
      if (Array.isArray(message)) for (const command of message) s.run(command as DxCommand);
    }
  } finally {
    s.dispose();
  }
}

/**
 * The ONE ordered channel of a webview, for every write and every read Rust makes of an element: a message
 * is `{ id, ops }`, its ops run in the order received (one message after the other, each in one JS turn),
 * and a message with an `id` is answered with `{ id, results }` on the same channel. A message without an
 * `id` is fire-and-forget: its failed ops are logged. One channel means a write is ordered before the
 * read that follows it, which separate evals do not guarantee on desktop.
 */
async function pump(raw: DioxusChannel): Promise<void> {
  const ch = channel(raw);
  for (;;) {
    const message = (await ch.recv()) as DxPumpMessage | null;
    if (!message || !Array.isArray(message.ops)) continue;
    const results = transaction(message.ops);
    if (typeof message.id === "number") ch.send({ id: message.id, results });
    else for (const result of results) if ("err" in result) console.warn("dx bridge:", result.err);
  }
}

let watching = false;
/**
 * The page-lifetime listeners of the discrete transitions of the slots the page writes: focus (one document-wide
 * slot), and the open state of a popover or dialog. Each takes a number and reports it on the inbound channel, so a
 * Rust write decided before Rust saw the transition is dropped by its fence.
 */
function watchTransitions(): void {
  if (watching) return;
  watching = true;
  const on = (type: string, slot: string) =>
    W.document.addEventListener(type, (event: Event) => { // listener-ok: page-lifetime transition listener of the inbound eval
      const el = event.target;
      if (el && typeof el === "object") transition(el, slot, (frame) => toRust({ ...frame, sub: 0 }));
    }, true);
  on("focusin", "focus");
  // focus leaving the document (a removed element, a closed window) has no focusin after it: the focusout mints
  W.document.addEventListener("focusout", (event: FocusEvent) => { // listener-ok: page-lifetime transition listener of the inbound eval
    if (event.relatedTarget == null) transition(W.document, "focus", (frame) => toRust({ ...frame, sub: 0 }));
  }, true);
  on("beforetoggle", "open");
  on("cancel", "open");
}

/**
 * The webview's one inbound eval: every scope that took a `sub` id sends its frames here, so Rust takes every number
 * the page minted whether or not the scope's own eval is still listened to. It never receives.
 */
async function inbound(raw: DioxusChannel): Promise<void> {
  inboundChannel = channel(raw);
  watchTransitions();
  for (const frame of heldFrames.splice(0)) inboundChannel.send(frame);
  W.document.documentElement.setAttribute("data-dx-bridge", "ready");
  for (;;) await inboundChannel.recv();
}

/** `call` for a bespoke script: a dropped (stale) call answers null. */
const callPublic: DxBridge["call"] = (target, method, args) => {
  const value = call(target, method, args);
  return value === STALE ? null : value;
};

/** The page executor, installed once with the bridge (`lib/executor.ts`). */
let executor: ReturnType<typeof createExecutor> | null = null;

if (!W.__dxBridge) {
  executor = createExecutor(W, { apply: (site, effect, el) => applyEffect(site, effect, el), asRust });
  const bridge: DxBridge = {
    version: 3,
    channel,
    scope,
    serve,
    inbound,
    pump,
    call: callPublic,
    get,
    set: (target, name, value) => void set(target, name, value),
    transaction,
    execute: () => executor?.execute(),
    behaviours,
    register,
    kernel,
  };
  Object.defineProperty(W, "__dxApplying", { get: () => applying, enumerable: false, configurable: false });
  Object.defineProperty(W, "__dxBridge", { value: Object.freeze(bridge), writable: false, configurable: false, enumerable: true });
}

export {};
