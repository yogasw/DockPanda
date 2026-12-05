// Autosave for the manifest editor: debounce, one save in flight, latest change wins.
// Pure logic (no DOM, no globals) so it runs under `node --test` with a fake clock.
//
//   const auto = createAutosave({ save, validate, onState });
//   auto.change(value, 0);          // a toggle or select: save now
//   auto.change(value, 400);        // a text field: 400 ms after the last keystroke
//   auto.change(value, 800);        // the JSON editor: only valid text is ever passed in
//   auto.invalid("Not valid JSON", 800); // half-typed text: calm "typing", never a save
//   await auto.flush();             // blur, tab switch, close: save a pending valid change now
//
// States reported to `onState({ state, message })`:
//   typing  a change is waiting for its debounce, or the text is half-typed
//   saving  validating or writing
//   saved   the latest change is stored
//   invalid the latest change failed validation (message = first problem); nothing was saved
//   error   the save itself failed (message = reason); the change is kept and tried again on the next edit

const NONE = Symbol("none");

/**
 * @param {object} options
 * @param {(value: unknown) => Promise<unknown>|unknown} options.save   stores a value
 * @param {(value: unknown) => Promise<string|null|undefined>|string|null|undefined} [options.validate]
 *        resolves with the first problem as text, or nothing when the value is fine
 * @param {(event: { state: string, message?: string }) => void} [options.onState]
 */
export function createAutosave({ save, validate, onState = () => {}, setTimer = setTimeout, clearTimer = clearTimeout }) {
  const key = (value) => JSON.stringify(value);
  let timer = null; // the debounce
  let timerValue = NONE; // what the debounce will save
  let settle = null; // "typing" turns into "invalid" after this delay
  let settleNow = null; // shows that "invalid" right away
  let queued = NONE; // the newest value waiting for the writer
  let running = false;
  let saved = NONE; // key of the last stored value
  let waiters = [];
  let lastState = "";

  const emit = (state, message) => { lastState = state; onState(message === undefined ? { state } : { state, message }); };
  const stopTimer = () => { if (timer !== null) { clearTimer(timer); timer = null; } timerValue = NONE; };
  const stopSettle = () => { if (settle !== null) { clearTimer(settle); settle = null; settleNow = null; } };
  const busy = () => timer !== null || settle !== null || running || queued !== NONE;
  const wake = () => { if (!busy()) { const list = waiters; waiters = []; for (const resolve of list) resolve(); } };

  async function drain() {
    if (running) return;
    running = true;
    try {
      while (queued !== NONE) {
        const value = queued;
        queued = NONE;
        emit("saving");
        try {
          const problem = validate ? await validate(value) : null;
          if (problem) { if (queued === NONE) emit("invalid", problem); continue; }
          if (key(value) !== saved) { await save(value); saved = key(value); }
          if (queued === NONE && timer === null && settle === null) emit("saved");
        } catch (error) {
          if (queued === NONE) emit("error", String(error && error.message ? error.message : error));
        }
      }
    } finally { running = false; wake(); }
  }

  const run = (value) => { stopTimer(); stopSettle(); queued = value; void drain(); };

  return {
    /** Schedules `value`: `delay` 0 saves now, otherwise after `delay` ms without another change. */
    change(value, delay = 0) {
      stopTimer(); stopSettle();
      if (delay <= 0) { run(value); return; }
      timerValue = value;
      emit("typing");
      timer = setTimer(() => { timer = null; const next = timerValue; timerValue = NONE; run(next); }, delay);
    },
    /** The text cannot be saved (half-typed JSON): drop any pending save, show "typing", then "invalid" after `delay`. */
    invalid(message, delay = 0) {
      stopTimer(); stopSettle();
      if (delay <= 0) { emit("invalid", message); wake(); return; }
      emit("typing");
      settleNow = () => { settle = null; settleNow = null; emit("invalid", message); wake(); };
      settle = setTimer(settleNow, delay);
    },
    /** Saves a pending valid change now, or shows the pending problem now. Resolves once everything settled. */
    flush() {
      if (timer !== null) { const next = timerValue; stopTimer(); run(next); }
      if (settle !== null) { const show = settleNow; clearTimer(settle); show(); }
      return this.idle();
    },
    /** Forgets anything pending (a different document was loaded); a save in flight still completes. */
    cancel() { stopTimer(); stopSettle(); queued = NONE; wake(); },
    /** The value on screen is what is stored: nothing to save until it changes. */
    baseline(value) { saved = key(value); this.cancel(); },
    /** Resolves when no change is waiting and no save is running. */
    idle() { return busy() ? new Promise((resolve) => waiters.push(resolve)) : Promise.resolve(); },
    get state() { return lastState; },
    get pending() { return busy(); },
  };
}
