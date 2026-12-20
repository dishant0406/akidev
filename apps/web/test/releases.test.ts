// Tests for how releases are worded, grouped and matched to what is playing.

import assert from "node:assert/strict";
import test from "node:test";

import {
  groupReleases,
  languageLine,
  languageName,
  languagesFound,
  orderReleases,
  playingRelease,
  releaseFacts,
  releaseHeadline,
  releaseSources,
  releaseTags,
  seedersLabel,
  sizeLabel,
  splitByLanguage,
} from "../src/lib/releases.ts";
import type { Release } from "../src/types/media.ts";

function release(patch: Partial<Release>): Release {
  return {
    id: "a".repeat(40),
    title: "Show S01E01 1080p WEB-DL x264 AAC",
    size_bytes: 1_400_000_000,
    seeders: 66,
    source: "knaben",
    resolution: 1080,
    codec: "h264",
    audio: "compressed",
    pack: false,
    uncommon: false,
    cached: null,
    ...patch,
  };
}

test("a release is worded in reading order, without what the name did not say", () => {
  assert.deepEqual(releaseFacts(release({})), ["1080p", "H.264", "1.4 GB", "66 seeders"]);
  assert.deepEqual(
    releaseFacts(release({ resolution: 2160, codec: "hevc", audio: "lossless", pack: true, seeders: 1 })),
    ["4K", "HEVC", "Lossless", "1.4 GB", "1 seeder", "Season pack"],
  );
  assert.deepEqual(releaseFacts(release({ resolution: null, codec: null, size_bytes: null, seeders: 0 })), ["0 seeders"]);
});

test("missing or invalid seeders are unknown, never zero", () => {
  for (const count of [null, -1, 1.5, NaN, Infinity, 0x1_0000_0000]) {
    assert.equal(seedersLabel(count), "Seeders unknown");
  }
  assert.equal(seedersLabel(0), "0 seeders");
  assert.equal(seedersLabel(1), "1 seeder");
  assert.equal(seedersLabel(0xffff_ffff), "4294967295 seeders");
  assert.ok(releaseFacts(release({ seeders: null })).includes("Seeders unknown"));
});

test("provenance works on old servers and retains every contributing source", () => {
  assert.deepEqual(releaseSources(release({})), ["knaben"]);
  assert.deepEqual(releaseSources(release({ sources: [] })), ["knaben"]);
  assert.deepEqual(releaseSources(release({ sources: [" nyaa ", "knaben", "nyaa", ""] })), ["nyaa", "knaben"]);
  assert.deepEqual(releaseSources(release({ source: "", sources: [] })), []);
});

test("sizes use decimal units and round small ones to megabytes", () => {
  assert.equal(sizeLabel(1_400_000_000), "1.4 GB");
  assert.equal(sizeLabel(734_003_200), "734 MB");
  assert.equal(sizeLabel(10), "1 MB");
  assert.equal(sizeLabel(null), null);
  assert.equal(sizeLabel(0), null);
});

test("uncommon formats follow the rest, each group keeping the server's order", () => {
  const list = [
    release({ id: "1" }),
    release({ id: "2", uncommon: true }),
    release({ id: "3" }),
    release({ id: "4", uncommon: true }),
  ];
  const { common, other } = groupReleases(list);
  assert.deepEqual(common.map((r) => r.id), ["1", "3"]);
  assert.deepEqual(other.map((r) => r.id), ["2", "4"]);
});

test("the playing release is the picked one, else the one the play request named by title", () => {
  const list = [release({ id: "1", title: "A" }), release({ id: "2", title: "B" })];
  assert.equal(playingRelease(list, "2", "A"), "2");
  assert.equal(playingRelease(list, null, "B"), "2");
  assert.equal(playingRelease(list, null, "gone"), null);
  assert.equal(playingRelease(list, null, null), null);
});

test("a language is named from its code, and a title that names none has no language line", () => {
  assert.equal(languageName("hi"), "Hindi");
  assert.equal(languageName("pt-BR"), "Brazilian Portuguese");
  assert.equal(languageLine(release({ languages: ["hi", "en"] })), "Hindi + English");
  assert.equal(languageLine(release({ languages: [] })), null);
  assert.equal(languageLine(release({})), null);
});

test("a row is worded as language, picture and size", () => {
  assert.equal(releaseHeadline(release({ languages: ["hi"] })), "Hindi · 1080p · 1.4 GB");
  assert.equal(releaseHeadline(release({})), "1080p · 1.4 GB");
  assert.equal(releaseHeadline(release({ resolution: null, size_bytes: null })), "");
});

test("the languages found are counted once per release, most common first", () => {
  const list = [
    release({ languages: ["hi", "en"] }),
    release({ languages: ["hi"] }),
    release({ languages: ["ta"] }),
    release({ languages: ["en", "en"] }),
    release({}),
  ];
  assert.deepEqual(languagesFound(list), [
    { code: "en", count: 2 },
    { code: "hi", count: 2 },
    { code: "ta", count: 1 },
  ]);
  assert.deepEqual(languagesFound([release({})]), []);
});

test("tags promise or warn only what the data says", () => {
  assert.deepEqual(releaseTags(release({ cached: true, dual_audio: true }), true), ["Starts fast", "Two audio tracks"]);
  assert.deepEqual(releaseTags(release({ seeders: 2 }), true), ["Few people sharing"]);
  // A copy the debrid service holds starts at once, however few share it.
  assert.deepEqual(releaseTags(release({ seeders: 2, cached: true }), true), ["Starts fast"]);
  // Unknown seeders are not few.
  assert.deepEqual(releaseTags(release({ seeders: null }), true), []);
  const size = 4 * 1024 ** 3;
  assert.deepEqual(releaseTags(release({ size_bytes: size }), false), ["Large file"]);
  assert.deepEqual(releaseTags(release({ size_bytes: size }), true), []);
  assert.deepEqual(releaseTags(release({ pack: true }), false), ["Season pack"]);
});

test("smallest puts the lightest first and the ones with no size last, and best changes nothing", () => {
  const big = release({ id: "b".repeat(40), size_bytes: 9e9 });
  const small = release({ id: "c".repeat(40), size_bytes: 1e9 });
  const unknown = release({ id: "d".repeat(40), size_bytes: null });
  const list = [unknown, big, small];
  assert.deepEqual(orderReleases(list, "smallest").map((r) => r.id), [small.id, big.id, unknown.id]);
  assert.equal(orderReleases(list, "best"), list);
  assert.deepEqual(list.map((r) => r.id), [unknown.id, big.id, small.id]);
});

test("the releases that name a language are split from the rest, each keeping its order", () => {
  const a = release({ id: "a".repeat(40), languages: ["hi"] });
  const b = release({ id: "b".repeat(40) });
  const c = release({ id: "c".repeat(40), languages: ["en", "hi"] });
  const { named, rest } = splitByLanguage([a, b, c], "hi");
  assert.deepEqual(named.map((r) => r.id), [a.id, c.id]);
  assert.deepEqual(rest.map((r) => r.id), [b.id]);
});
