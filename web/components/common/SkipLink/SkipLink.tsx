"use client";

import type { MouseEvent, ReactNode } from "react";

/**
 * Skip-to-main-content link — WCAG 2.1 SC 2.4.1 (Bypass Blocks), issue
 * #696 / #698.
 *
 * The app renders a command launcher, two network banners, an error boundary
 * and the analytics layer above the page content. A keyboard user therefore
 * tabs through all of that on every route change. This link is the first
 * focusable element on the page, is visually hidden until focused, and moves
 * focus (not just the scroll position) to `<main id="main-content">`.
 *
 * Following a bare `#hash` only moves the browser's sequential-focus starting
 * point, and not consistently across browsers, so activation (click, or Enter
 * on the focused link) is handled explicitly: the target is made focusable if
 * needed, focused, and scrolled into view. The next Tab then continues from
 * inside the main content instead of from the header.
 *
 * `href` is kept so the link still works as a plain anchor before hydration.
 */
export function focusSkipTarget(targetId: string): boolean {
  if (typeof document === "undefined") return false;
  const target = document.getElementById(targetId);
  if (!target) return false;

  // A non-interactive element such as <main> can only take programmatic focus
  // with a tabindex. `-1` keeps it out of the Tab order.
  if (!target.hasAttribute("tabindex")) {
    target.setAttribute("tabindex", "-1");
  }

  target.focus({ preventScroll: true });
  target.scrollIntoView?.({ block: "start" });
  return document.activeElement === target;
}

export function SkipLink({
  targetId = "main-content",
  children = "Skip to main content",
}: {
  targetId?: string;
  children?: ReactNode;
}) {
  const onClick = (event: MouseEvent<HTMLAnchorElement>) => {
    // Only take over when the target exists; otherwise let the browser follow
    // the anchor as a fallback.
    if (focusSkipTarget(targetId)) {
      event.preventDefault();
    }
  };

  return (
    <a href={`#${targetId}`} className="skip-link" onClick={onClick}>
      {children}
    </a>
  );
}

export default SkipLink;
