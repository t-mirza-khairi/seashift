import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { subscribeCaseEvents, type CaseEventsConnection } from "./caseEvents";

// EventSource palsu: cukup untuk memicu open/error/event dari test.
class FakeSource {
  static CLOSED = 2;
  static all: FakeSource[] = [];
  readyState = 0;
  onopen: (() => void) | null = null;
  onerror: (() => void) | null = null;
  listeners: Record<string, (e: MessageEvent) => void> = {};
  closed = false;
  constructor(public url: string) {
    FakeSource.all.push(this);
  }
  addEventListener(name: string, fn: (e: MessageEvent) => void) {
    this.listeners[name] = fn;
  }
  close() {
    this.closed = true;
    this.readyState = 2;
  }
  /** Server menolak / proxy 502: browser berhenti menyambung ulang. */
  fail() {
    this.readyState = 2;
    this.onerror?.();
  }
}

const ID = "3f2b9c1e-8a4d-4f6e-9b2a-1c7d5e8f0a3b";

describe("subscribeCaseEvents", () => {
  let states: CaseEventsConnection[];
  const handlers = () => ({ onStep: vi.fn(), onStatus: vi.fn(), onConnection: (s: CaseEventsConnection) => states.push(s) });

  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal("EventSource", FakeSource);
    FakeSource.all = [];
    states = [];
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("membuka stream Kasus dan meneruskan event step", () => {
    const h = handlers();
    subscribeCaseEvents(ID, h);
    const source = FakeSource.all[0];
    expect(source.url).toBe(`/api/cases/${ID}/events`);
    source.onopen?.();
    source.listeners.step({ data: JSON.stringify({ seq: 1 }) } as MessageEvent);
    expect(h.onStep).toHaveBeenCalledWith({ seq: 1 });
    expect(states).toEqual(["connecting", "open"]);
  });

  it("stream yang ditutup server dibuka lagi setelah jeda", () => {
    subscribeCaseEvents(ID, handlers());
    FakeSource.all[0].fail();
    expect(states.at(-1)).toBe("reconnecting");
    vi.advanceTimersByTime(30_000);
    expect(FakeSource.all).toHaveLength(2);
  });

  it("menyerah setelah batas percobaan dan melapor closed", () => {
    subscribeCaseEvents(ID, handlers());
    for (let i = 0; i < 10; i++) {
      FakeSource.all.at(-1)!.fail();
      vi.advanceTimersByTime(60_000);
    }
    expect(states.at(-1)).toBe("closed");
    expect(FakeSource.all.length).toBeLessThanOrEqual(6);
  });

  it("percobaan berhasil mengatur ulang hitungan", () => {
    subscribeCaseEvents(ID, handlers());
    for (let i = 0; i < 4; i++) {
      FakeSource.all.at(-1)!.fail();
      vi.advanceTimersByTime(60_000);
    }
    FakeSource.all.at(-1)!.onopen?.();
    FakeSource.all.at(-1)!.fail();
    expect(states.at(-1)).toBe("reconnecting");
  });

  it("close() menutup stream dan membatalkan percobaan yang tertunda", () => {
    const close = subscribeCaseEvents(ID, handlers());
    FakeSource.all[0].fail();
    close();
    vi.advanceTimersByTime(60_000);
    expect(FakeSource.all).toHaveLength(1);
    expect(FakeSource.all[0].closed).toBe(true);
  });
});
