import { useEffect } from 'react';
import { focusBoundary, needsFocusReveal } from '../lib/focus';
export function useFocusVisibility() {
  useEffect(() => {
    let frame = 0;
    const reveal = (event: FocusEvent) => {
      const element = event.target;
      if (
        !(element instanceof HTMLElement) ||
        !element.matches('button,input,textarea,select,[role="combobox"]')
      )
        return;
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        if (
          element.isConnected &&
          needsFocusReveal(element.getBoundingClientRect(), innerWidth, innerHeight)
        ) {
          element.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' });
        }
      });
    };
    const cycle = (event: KeyboardEvent) => {
      if (
        event.key !== 'Tab' ||
        event.defaultPrevented ||
        event.ctrlKey ||
        event.altKey ||
        event.metaKey
      )
        return;
      // Native dialogs and Radix menus manage their own focus scope.
      if (document.querySelector('dialog[open],[role="dialog"],[role="listbox"],[role="menu"]'))
        return;
      const root = document.querySelector('.shell,.quick-panel');
      if (!root) return;
      const controls = [
        ...root.querySelectorAll<HTMLElement>('button,input,textarea,select,a[href],[tabindex]'),
      ].filter(
        (e) =>
          e.tabIndex >= 0 &&
          !e.matches(':disabled') &&
          !!e.getClientRects().length &&
          getComputedStyle(e).visibility !== 'hidden' &&
          !e.closest('[hidden],[inert],[aria-hidden="true"]'),
      );
      const destination = focusBoundary(
        controls.indexOf(document.activeElement as HTMLElement),
        controls.length,
        event.shiftKey,
      );
      if (destination !== null) {
        event.preventDefault();
        controls[destination].focus();
      }
    };
    document.addEventListener('focusin', reveal);
    document.addEventListener('keydown', cycle);
    return () => {
      document.removeEventListener('focusin', reveal);
      document.removeEventListener('keydown', cycle);
      cancelAnimationFrame(frame);
    };
  }, []);
}
