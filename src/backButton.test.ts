import { beforeEach, describe, expect, it, vi } from "vitest";

const state = vi.hoisted(() => ({
  listeners: [] as { handler: () => void; unregistered: boolean }[],
}));

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true }));
vi.mock("./platform", () => ({ isMobilePlatform: () => true }));
vi.mock("@tauri-apps/api/app", () => ({
  onBackButtonPress: vi.fn(async (handler: () => void) => {
    const entry = { handler, unregistered: false };
    state.listeners.push(entry);
    return {
      unregister: async () => {
        entry.unregistered = true;
      },
    };
  }),
}));

const flush = async () => {
  await new Promise((resolve) => setTimeout(resolve, 0));
};

describe("tombol kembali Android", () => {
  let back: typeof import("./backButton");

  beforeEach(async () => {
    vi.resetModules();
    state.listeners.length = 0;
    back = await import("./backButton");
  });

  it("tidak memasang listener bila tidak ada penangan", async () => {
    await flush();
    expect(back.backStackDepth()).toBe(0);
    expect(state.listeners).toHaveLength(0);
  });

  it("menjalankan penangan paling atas lebih dulu", async () => {
    const calls: string[] = [];
    back.pushBackHandler(() => calls.push("pertama"));
    const releaseSecond = back.pushBackHandler(() => calls.push("kedua"));
    await flush();

    expect(state.listeners).toHaveLength(1);
    state.listeners[0].handler();
    expect(calls).toEqual(["kedua"]);

    releaseSecond();
    await flush();
    state.listeners[0].handler();
    expect(calls).toEqual(["kedua", "pertama"]);
  });

  it("melepas listener saat semua penangan ditutup", async () => {
    const release = back.pushBackHandler(() => undefined);
    await flush();
    expect(state.listeners).toHaveLength(1);

    release();
    await flush();

    expect(back.backStackDepth()).toBe(0);
    expect(state.listeners[0].unregistered).toBe(true);
  });

  it("melepas penangan yang tidak teratas tanpa mengganggu yang lain", async () => {
    const calls: string[] = [];
    const releaseFirst = back.pushBackHandler(() => calls.push("pertama"));
    back.pushBackHandler(() => calls.push("kedua"));
    await flush();

    releaseFirst();
    await flush();
    state.listeners[0].handler();

    expect(calls).toEqual(["kedua"]);
    expect(back.backStackDepth()).toBe(1);
  });
});
