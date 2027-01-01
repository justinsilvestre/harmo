import { el } from "../dom/element";
import type { LaneBox } from "../lanes/lane";
import { type Selection, selectionKey } from "../selection";
import { type TimeAxis, xAtTime } from "../timeAxis";
import type { LaneDrawing } from "./laneView";

/** The gap left between neighbouring boxes, in pixels. */
export const BOX_GAP = 2;

/** The tab on the corner of each box that is open to interpretation. */
const tabs = new WeakMap<HTMLElement, HTMLElement>();

/** How far a tab reaches inside its box from the box's right edge, in pixels. */
const TAB_INSET = 9;

/** The width of a typical letter of a small label, in pixels. */
const SMALL_LETTER_WIDTH = 7;

export function newBox(row: HTMLElement, box: LaneBox, drawing: LaneDrawing): HTMLElement {
  const mark =
    box.mark === undefined ? null : el("i", "box-mark", [], { "data-time": String(box.mark) });
  const tag = box.selection ? "button" : "div";
  const flashes = drawing.flashBefore !== undefined && box.start < drawing.flashBefore;
  const element = el(tag, boxClass(box, flashes), [mark, el("span", "box-label", box.label)]);
  element.dataset.start = String(box.start);
  if (flashes) endFlashWhenDone(element);
  if (box.selection) makeSelectable(element, box.selection, drawing.onSelect);
  row.append(element);
  if (needsTab(box)) tabs.set(element, openTab(row, element));
  return element;
}

/** Takes the flash off a box once it has run, so that a box that stays in the lanes is not taken for a new one. */
function endFlashWhenDone(element: HTMLElement): void {
  element.addEventListener("animationend", () => element.classList.remove("box-flash"), {
    once: true,
  });
}

/**
 * Reports whether a box where other readings are offered needs a mark of its own.
 * Readings joined in one block show it by their form, so only a box that stands alone needs one.
 */
function needsTab(box: LaneBox): boolean {
  return box.uncertain && (box.block === undefined || box.block === "only");
}

/**
 * Builds the mark of a box where other readings are offered: a tab on the corner of its outline,
 * which belongs to the box as a whole and takes no room from its label.
 */
function openTab(row: HTMLElement, element: HTMLElement): HTMLElement {
  const words = "Other readings are offered here";
  const tab = el("span", "q-tab", "?", { title: words, role: "img", "aria-label": words });
  tab.addEventListener("click", () => element.click());
  row.append(tab);
  return tab;
}

/** Returns the width a box may take up to the next box of its row, for a box that has a fuller label. */
export function roomAfter(box: LaneBox, row: LaneBox[], axis: TimeAxis): number {
  if (!box.longLabel) return 0;
  const later = row.filter((other) => other.start > box.start).map((other) => other.start);
  const until = later.length > 0 ? xAtTime(axis, Math.min(...later)) : axis.width;
  return until - xAtTime(axis, box.start) - BOX_GAP;
}

/** Places a box under its music and returns its width. A fuller label that fits the room widens the box. */
export function placeBox(element: HTMLElement, box: LaneBox, axis: TimeAxis, room: number): string {
  const left = xAtTime(axis, box.start);
  const fuller = box.longLabel ? labelWidth(box.longLabel) : Infinity;
  const natural = Math.max(1, xAtTime(axis, box.end) - left - BOX_GAP);
  const fits = fuller <= (box.keepsWidth ? natural : room);
  const width = fits ? Math.max(natural, fuller) : natural;
  if (box.longLabel)
    element.querySelector(".box-label")!.textContent = fits ? box.longLabel : box.label;
  element.style.left = `${left.toFixed(1)}px`;
  element.style.width = `${width.toFixed(1)}px`;
  element.title = box.hint;
  const tab = tabs.get(element);
  if (tab) tab.style.left = `${(left + width - TAB_INSET).toFixed(1)}px`;
  element.dataset.end = String(box.end);
  element.dataset.label = box.label;
  const mark = element.querySelector<HTMLElement>(":scope > .box-mark");
  if (mark && box.mark !== undefined)
    mark.style.left = `${(xAtTime(axis, box.mark) - left).toFixed(1)}px`;
  if (box.mark !== undefined)
    element.style.setProperty(
      "--after-mark",
      `${(left + width - xAtTime(axis, box.mark)).toFixed(1)}px`,
    );
  return width.toFixed(1);
}

/** Estimates the width of a box that shows a label in the small type of the phrase and cadence lanes. */
function labelWidth(label: string): number {
  return label.length * SMALL_LETTER_WIDTH + 14;
}

export function removeBox(element: HTMLElement): void {
  tabs.get(element)?.remove();
  element.remove();
}

/** Returns the classes that give a box its look. A box that flashes replaces an earlier hearing. */
export function boxClass(box: LaneBox, flashes: boolean): string {
  return [
    "box",
    `box-${box.texture}`,
    box.uncertain && "box-uncertain",
    box.strength && `box-${box.strength}`,
    box.block && `block block-${box.block}`,
    box.revised && "box-revised",
    box.ghost && "box-ghost",
    box.open && "box-open",
    box.look && `look-${box.look}`,
    flashes && "box-flash",
  ]
    .filter(Boolean)
    .join(" ");
}

function makeSelectable(
  element: HTMLElement,
  selection: Selection,
  onSelect: (selection: Selection) => void,
): void {
  element.setAttribute("type", "button");
  element.setAttribute("tabindex", "-1");
  element.dataset.key = selectionKey(selection);
  element.addEventListener("click", () => onSelect(selection));
}
