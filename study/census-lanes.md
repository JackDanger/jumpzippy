# BCJ census lanes — umbrella riding the native transforms

_Receipt, 2026-12-07, branch `perf/native-transforms`. Box: aarch64 Neoverse-V1, 4 cores.
7zz 25.01 (arm64, `7zippy/vendor/bin/7zz`)._

**Verdict on "census decode walls for the BCJ lanes ≤ 1.00× ours/7zz": NO-GO from
jumpzippy.** The receipt is below. The BCJ lanes are bounded by the LZMA2 decode band they
ride on (1.38× on this umbrella build; 1.08× in census v24), and the filter itself
can no longer move them. With all six transforms native, plus the
umbrella-side in-place hop lever (scratch, not landed), the BCJ lanes come out
**at or below the LZMA2-only band** (x86 1.339×, arm 1.364× vs lzma2 1.376×).
Our BCJ hop now costs less than 7zz's filter+mixer hop. What's left is the LZMA2 range
decoder (lazippy's DECODE_LEDGER campaign), not jumpzippy.

## Setup (scratch only; the 7zippy checkout is untouched)

`/tmp/jz-umb/{before,after,lever}/7zippy` are clones of the local 7zippy checkout at
`b1845fb`, built `--release` with default features. The sibling crates are symlinked to
their local checkouts (lazippy `49ff54d`, lazippier `8d45a33`, …), so all three
builds share everything except:

| build | jumpzippy | 7zippy |
|---|---|---|
| before | `main` (`82c8891`: x86 F50-native, the rest on lzma-rust2) | as-is |
| after | this branch (all six native) | as-is (**the umbrella rides the native paths unchanged**) |
| lever | this branch | + the 22-line hop diff below |

The **after** umbrella's own test suite passes against this branch, and so does the lever's
(234 passed, 0 failed). Every timed archive is first checked with `7zippy t` on both builds.

Lanes (`scripts/census_lanes.py`, 7zz writes every archive, `-mmt=1 -mx=5`):
`lzma2` = `-m0=lzma2 -mf=off` (the LZMA2-only band), `x86` = `-m0=bcj -m1=lzma2`
(census `bcj_x86` / `chain_bcj` filter), `arm` = `-m0=arm -m1=lzma2` (census
`chain_arm` filter). Each wall is ours over the best-of-`-mmt=1..4` 7zz `t`, median of 5,
on the 12 census members.

## Result 1 — before vs after (jumpzippy native, umbrella unchanged)

| lane | before / 7zz (geomean) | after / 7zz (geomean) | after / before |
|---|---:|---:|---:|
| lzma2 | 1.383 | 1.381 | 0.998 |
| x86 | 1.425 | 1.416 | 0.994 |
| arm | 1.453 | 1.443 | 0.993 |

The filter is now a rounding error in the lane. The x86 and ARM lanes sit only +0.035 and
+0.06 above the LZMA2 band. That remainder isn't the filter (the section grids put
native ARM at ≈ 0.4 ms per 6 MB member). It's the umbrella hop: `eval_coder` does
`cache[dep_out].clone()` of the whole LZMA2 output, and then
`Coder::decode(&[u8]) -> Vec` forces one more full copy into the filter.

| member | lane | best 7zz ms | before ms | after ms | before / 7zz | after / 7zz |
|---|---|---:|---:|---:|---:|---:|
| ooffice | lzma2 | 97.9 | 139.2 | 139.4 | 1.422 | 1.424 |
| ooffice | x86 | 89.5 | 131.2 | 129.2 | 1.466 | 1.444 |
| ooffice | arm | 100.3 | 148.0 | 147.2 | 1.475 | 1.467 |
| reymont | lzma2 | 56.9 | 78.3 | 78.8 | 1.378 | 1.386 |
| reymont | x86 | 59.5 | 86.6 | 86.0 | 1.455 | 1.446 |
| reymont | arm | 57.4 | 86.5 | 84.9 | 1.509 | 1.481 |
| sao | lzma2 | 156.1 | 227.8 | 227.4 | 1.460 | 1.457 |
| sao | x86 | 157.4 | 234.1 | 231.6 | 1.487 | 1.471 |
| sao | arm | 156.9 | 237.1 | 235.5 | 1.511 | 1.501 |
| x-ray | lzma2 | 194.8 | 300.1 | 300.0 | 1.541 | 1.540 |
| x-ray | x86 | 200.8 | 311.3 | 310.5 | 1.550 | 1.546 |
| x-ray | arm | 197.5 | 311.5 | 311.6 | 1.577 | 1.578 |
| xml | lzma2 | 24.0 | 31.3 | 31.1 | 1.303 | 1.296 |
| xml | x86 | 26.0 | 37.1 | 36.7 | 1.427 | 1.412 |
| xml | arm | 24.6 | 37.7 | 36.8 | 1.533 | 1.495 |
| armexe.elf | lzma2 | 21.0 | 28.7 | 28.3 | 1.365 | 1.346 |
| armexe.elf | x86 | 21.9 | 30.0 | 29.8 | 1.366 | 1.357 |
| armexe.elf | arm | 22.0 | 30.1 | 30.0 | 1.371 | 1.367 |
| engine.wasm | lzma2 | 16.3 | 21.3 | 21.3 | 1.307 | 1.303 |
| engine.wasm | x86 | 17.2 | 22.2 | 22.2 | 1.294 | 1.296 |
| engine.wasm | arm | 17.1 | 22.3 | 22.6 | 1.303 | 1.321 |
| markup.xml | lzma2 | 68.3 | 94.9 | 94.3 | 1.390 | 1.381 |
| markup.xml | x86 | 70.8 | 103.0 | 103.4 | 1.456 | 1.462 |
| markup.xml | arm | 71.2 | 105.2 | 104.9 | 1.477 | 1.472 |
| minjs.min.js | lzma2 | 36.8 | 50.1 | 50.3 | 1.362 | 1.369 |
| minjs.min.js | x86 | 38.5 | 54.9 | 54.1 | 1.424 | 1.405 |
| minjs.min.js | arm | 37.8 | 54.7 | 54.1 | 1.446 | 1.432 |
| photo.jpg | lzma2 | 195.3 | 279.3 | 279.4 | 1.430 | 1.430 |
| photo.jpg | x86 | 198.9 | 289.5 | 289.2 | 1.456 | 1.454 |
| photo.jpg | arm | 196.1 | 289.4 | 288.8 | 1.476 | 1.473 |
| symbols.dwarf | lzma2 | 15.6 | 19.8 | 19.7 | 1.270 | 1.269 |
| symbols.dwarf | x86 | 16.2 | 21.1 | 21.1 | 1.300 | 1.299 |
| symbols.dwarf | arm | 16.1 | 21.3 | 20.9 | 1.322 | 1.301 |
| winexe.exe | lzma2 | 49.3 | 68.6 | 68.5 | 1.390 | 1.389 |
| winexe.exe | x86 | 49.8 | 71.3 | 70.8 | 1.433 | 1.421 |
| winexe.exe | arm | 50.6 | 74.1 | 73.8 | 1.464 | 1.457 |

## Result 2 — after vs lever (umbrella hop in place)

| lane | after / 7zz (geomean) | lever / 7zz (geomean) | lever / after |
|---|---:|---:|---:|
| lzma2 | 1.378 | 1.376 | 0.999 |
| x86 | 1.410 | 1.339 | 0.950 |
| arm | 1.435 | 1.364 | 0.951 |

Removing the two full-stream copies takes
both BCJ lanes about 5% down, to below the LZMA2-only band (7zz pays its own
filter hop, and ours is now cheaper).

| member | lane | best 7zz ms | after ms | lever ms | after / 7zz | lever / 7zz |
|---|---|---:|---:|---:|---:|---:|
| ooffice | lzma2 | 99.4 | 139.4 | 139.7 | 1.403 | 1.406 |
| ooffice | x86 | 90.0 | 128.9 | 123.6 | 1.431 | 1.373 |
| ooffice | arm | 100.7 | 147.6 | 142.1 | 1.465 | 1.410 |
| reymont | lzma2 | 57.1 | 79.0 | 78.7 | 1.382 | 1.378 |
| reymont | x86 | 60.9 | 86.7 | 81.1 | 1.423 | 1.331 |
| reymont | arm | 59.1 | 85.8 | 80.3 | 1.452 | 1.359 |
| sao | lzma2 | 156.5 | 227.6 | 227.0 | 1.454 | 1.450 |
| sao | x86 | 157.5 | 232.3 | 225.5 | 1.476 | 1.432 |
| sao | arm | 156.7 | 234.8 | 228.1 | 1.498 | 1.456 |
| x-ray | lzma2 | 195.5 | 301.2 | 301.7 | 1.541 | 1.544 |
| x-ray | x86 | 200.6 | 311.5 | 304.1 | 1.553 | 1.516 |
| x-ray | arm | 197.3 | 311.4 | 304.3 | 1.578 | 1.543 |
| xml | lzma2 | 23.9 | 31.2 | 31.3 | 1.306 | 1.310 |
| xml | x86 | 26.0 | 36.4 | 31.8 | 1.399 | 1.222 |
| xml | arm | 24.4 | 35.9 | 31.4 | 1.469 | 1.285 |
| armexe.elf | lzma2 | 21.1 | 28.0 | 28.0 | 1.332 | 1.332 |
| armexe.elf | x86 | 22.0 | 29.7 | 28.7 | 1.352 | 1.307 |
| armexe.elf | arm | 22.0 | 29.9 | 28.9 | 1.359 | 1.314 |
| engine.wasm | lzma2 | 16.4 | 21.3 | 21.2 | 1.297 | 1.292 |
| engine.wasm | x86 | 17.1 | 22.3 | 21.5 | 1.305 | 1.257 |
| engine.wasm | arm | 17.1 | 22.2 | 21.5 | 1.301 | 1.258 |
| markup.xml | lzma2 | 69.6 | 95.1 | 94.7 | 1.366 | 1.360 |
| markup.xml | x86 | 72.9 | 103.2 | 96.5 | 1.417 | 1.325 |
| markup.xml | arm | 71.9 | 104.3 | 97.3 | 1.451 | 1.354 |
| minjs.min.js | lzma2 | 37.0 | 50.7 | 50.7 | 1.371 | 1.371 |
| minjs.min.js | x86 | 38.7 | 54.6 | 51.5 | 1.413 | 1.333 |
| minjs.min.js | arm | 38.0 | 54.7 | 51.5 | 1.440 | 1.353 |
| photo.jpg | lzma2 | 195.7 | 279.8 | 279.8 | 1.430 | 1.430 |
| photo.jpg | x86 | 198.6 | 289.1 | 283.4 | 1.456 | 1.427 |
| photo.jpg | arm | 196.4 | 288.5 | 282.8 | 1.469 | 1.440 |
| symbols.dwarf | lzma2 | 15.5 | 19.9 | 19.8 | 1.279 | 1.273 |
| symbols.dwarf | x86 | 16.4 | 21.1 | 20.1 | 1.289 | 1.225 |
| symbols.dwarf | arm | 16.1 | 21.0 | 20.0 | 1.299 | 1.238 |
| winexe.exe | lzma2 | 49.4 | 68.8 | 68.7 | 1.393 | 1.392 |
| winexe.exe | x86 | 50.2 | 71.5 | 68.0 | 1.426 | 1.356 |
| winexe.exe | arm | 50.5 | 73.7 | 70.1 | 1.459 | 1.388 |

### The lever (7zippy-side, for the umbrella to land; not part of this PR)

`Coder::decode_owned(Vec<u8>)` (additive, and the default calls `decode`), `BcjCoder`
overriding it with jumpzippy's new `<isa>::decode_in_place`, and `eval_coder` using
`take()` instead of `clone()` (F50 already argued this is safe because the walk enforces
single-in/single-out coders):

```diff
diff --git a/src/pipeline/bcj.rs b/src/pipeline/bcj.rs
index 99ec6c9..3a79e37 100644
--- a/src/pipeline/bcj.rs
+++ b/src/pipeline/bcj.rs
@@ -125,6 +125,19 @@ impl Coder for BcjCoder {
         Ok(self.apply_decode(packed))
     }
 
+    fn decode_owned(&self, mut buf: Vec<u8>, _unpacked_size: u64) -> SevenZippyResult<Vec<u8>> {
+        let pc = self.start_pos as u64;
+        match self.arch {
+            BcjArch::X86 => jumpzippy::x86::decode_in_place(&mut buf, pc),
+            BcjArch::PowerPc => jumpzippy::ppc::decode_in_place(&mut buf, pc),
+            BcjArch::Ia64 => jumpzippy::ia64::decode_in_place(&mut buf, pc),
+            BcjArch::Arm => jumpzippy::arm::decode_in_place(&mut buf, pc),
+            BcjArch::ArmThumb => jumpzippy::arm_thumb::decode_in_place(&mut buf, pc),
+            BcjArch::Sparc => jumpzippy::sparc::decode_in_place(&mut buf, pc),
+        }
+        Ok(buf)
+    }
+
     fn encode(&self, unpacked: &[u8]) -> SevenZippyResult<Vec<u8>> {
         Ok(self.apply_encode(unpacked))
     }
diff --git a/src/pipeline/coder_trait.rs b/src/pipeline/coder_trait.rs
index 9b8c97c..6568971 100644
--- a/src/pipeline/coder_trait.rs
+++ b/src/pipeline/coder_trait.rs
@@ -13,6 +13,11 @@ pub trait Coder: Send + Sync {
     /// output size (for sanity-checking and pre-allocation).
     fn decode(&self, packed: &[u8], unpacked_size: u64) -> SevenZippyResult<Vec<u8>>;
 
+    /// Decode an owned buffer (in-place filters skip a copy). Scratch lever.
+    fn decode_owned(&self, packed: Vec<u8>, unpacked_size: u64) -> SevenZippyResult<Vec<u8>> {
+        self.decode(&packed, unpacked_size)
+    }
+
     /// Encode `unpacked` → packed bytes. The packed size is whatever the coder
     /// produces; the caller records it as the folder's pack_size.
     fn encode(&self, unpacked: &[u8]) -> SevenZippyResult<Vec<u8>>;
diff --git a/src/pipeline/mod.rs b/src/pipeline/mod.rs
index 41a0f7c..88b9691 100644
--- a/src/pipeline/mod.rs
+++ b/src/pipeline/mod.rs
@@ -344,14 +344,14 @@ fn eval_coder<'a, 'p>(
                 eval_coder(dep_coder, folder, boxes, ctx, cache)?;
             }
             cache[dep_out]
-                .clone()
+                .take()
                 .ok_or_else(|| SevenZippyError::invalid_header("unresolved stream"))?
         }
     };
 
     let out_slot = ctx.coder_out_base[coder_idx];
     let expected = folder.unpack_sizes[out_slot];
-    let bytes = boxes[coder_idx].decode(&input, expected)?;
+    let bytes = boxes[coder_idx].decode_owned(input, expected)?;
     if bytes.len() as u64 != expected {
         return Err(SevenZippyError::invalid_header(format!(
             "coder {coder_idx} produced {} bytes, header says {expected}",
```

## Why ≤ 1.00× is out of jumpzippy's reach

- The LZMA2-only twin, with no BCJ at all, is 1.376–1.383× on this build. A BCJ
  lane decodes the same LZMA2 stream, so it can't drop below that band by more than
  7zz's own filter hop (≈ 2–4 ms per member, F50 §1).
- Census v24 (`/tmp/7zippy-census-v24`, today, a different 7zippy/lazippy build)
  puts the band at 1.080× and the BCJ lanes at bcj_x86 1.091×, chain_bcj 1.107×,
  chain_arm 1.129×. The same picture holds: +0.01…0.05 above the LZMA2 band, which is
  the hop the lever removes.
- So the BCJ lanes reach ≤ 1.00× once the LZMA2 decode band does (lazippy) and the
  umbrella lands the in-place hop (7zippy). jumpzippy now offers the in-place
  entry points the hop needs, for all six ISAs.

## Update 2026-12-08 — the lever as a 7zippy PR (JackDanger/7zippy#87, draft)

7zippy `main` (`2fef092`) already moves a stream that has a single consumer instead of
cloning it. #87 adds only the in-place half: `Coder::decode_owned` and
`BcjCoder → <isa>::decode_in_place`. Same 12 members and same method as above,
7zippy `main` vs #87, both built on this branch:

| lane | main / 7zz | #87 / 7zz | #87 / main |
|---|---:|---:|---:|
| lzma2 | 1.378 | 1.378 | 1.000 |
| x86 | 1.383 | 1.344 | 0.972 |
| arm | 1.405 | 1.367 | 0.973 |

The 7zippy workspace passes (248 / 0). #87 stays a draft until this PR merges,
because 7zippy's CI clones jumpzippy `main`.

### Re-measure on fresh siblings (2026-12-08)

The 1.378× band above came from stale local sibling checkouts (lazippy `49ff54d`,
lazippier `8d45a33`). Re-run on fresh GitHub clones (lazippy `4a7a6cb`, lazippier
`246d72d`, 7zippy `main` `2fef092` vs #87 applied on it), same 12 members, median of 5:

| lane | main / 7zz | #87 / 7zz | #87 / main |
|---|---:|---:|---:|
| lzma2 | 1.064 | 1.065 | 1.002 |
| x86 | 1.077 | 1.040 | 0.965 |
| arm | 1.101 | 1.060 | 0.963 |

With #87 both BCJ lanes sit **below** the LZMA2-only band (1.065×). The rest of the
distance to 1.00× is LZMA2 decode (lazippy), about 6.5 %.

### The LZMA2 lane: xzippy `perf/ffi-anchor-lzma2` (2026-12-08)

That remaining 6.5 % is closed in xzippy (lazippier) on branch
`perf/ffi-anchor-lzma2`. An FFI anchor against 7-Zip's `LzmaDec.c` and
`Asm/arm64/LzmaDecOpt.S` found the gap and measured each step; the receipts
are in that repo's `study/ffi-anchor.md`. Same 12 members, median of 5,
#87 on lazippier `main` vs #87 on the branch at `6cc6ec4`, two runs:

| lane | lazippier main / 7zz | branch / 7zz (run 1) | branch / 7zz (run 2) |
|---|---:|---:|---:|
| lzma2 | 1.064 | 0.985 | 0.984 |
| x86 | 1.037 | 0.962 | 0.962 |
| arm | 1.055 | 0.976 | 0.982 |

With #87 plus the xzippy branch, every BCJ lane decodes at or under 1.00× of 7zz.
