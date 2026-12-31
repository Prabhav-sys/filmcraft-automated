<!-- Apache-2.0 §4(b) notice: new file created 2026-12-31 for the FilmCraft AI automation blueprint; no upstream source file was modified. -->
# 05 — Trend & Topic Agent, Asset Sourcing, B-Roll & Ducking

> **Grounding:** [Architecture Audit](../ai/ARCHITECTURE_AUDIT.md) §§5, 9; [03 Pre-Pass](03-audio-intelligence-and-prepass.md); `AGENTS.md` rules 20, 23–26; `NOTICE`; `ATTRIBUTION.md`.

## 1. Daily topic discovery → EDL seed (human-gated)

`apps/ai-daemon` runs a scheduled, deterministic pipeline producing a `DailyBriefBundle` for **human approval**. It never starts an expensive render or publishes on its own.

```mermaid
flowchart LR
  A["Sources (mockable providers)"] --> B["Normalize + dedup by canonical URL/hash"]
  B --> C["Freshness decay + angle scoring"]
  C --> D["Brand-safety & licensing filter"]
  D --> E["DailyBriefBundle (schema-valid)"]
  E --> F["Human approval queue"]
  F -->|approved| G["Hook / script brief → AI-EDL seed"]
  F -->|rejected| H["Archive with reason"]
```

### Scoring model (policy, not measured performance)

For candidate `c` at age `Δt` hours, source reputation `r ∈ [0,1]`, audience fit `f ∈ [0,1]`, differentiation `d ∈ [0,1]`, brand risk `b ∈ [0,1]`:

```text
freshness(c) = exp(-λ · Δt)                  # λ = 0.06 for news, 0.01 for evergreen
base(c)      = 0.35·r + 0.40·f + 0.25·d
score(c)     = base(c) · freshness(c) · (1 - b)
```

Reject when `b > 0.2`, when `score(c) < threshold(format)`, or when canonical-URL / SimHash deduplication matches an item already used in the last `N` days (default `N = 14`). All weights live in a versioned config file with unit tests; they are **not** fitted to real retention data until Phase 12 telemetry exists (and any claimed improvement must be *measured* per `docs/agents.md`).

### `DailyBriefBundle` (strict schema)

```json
{
  "kind": "ai-daily-brief",
  "schema_version": "1.0.0",
  "date": "2026-12-31",
  "profile": { "format": "short_retention", "aspect": "9:16", "tone": "conversational" },
  "candidates": [
    {
      "id": "cand_001",
      "source_id": "mock_provider_a",
      "canonical_url": "https://example.invalid/topic/1",
      "title": "...",
      "captured_at": "2026-12-31T08:00:00Z",
      "score": 0.72,
      "freshness": 0.61,
      "brand_risk": 0.0,
      "angle": "...",
      "hook_seed": "...",
      "approval": "pending"
    }
  ],
  "dedup_stats": { "raw": 0, "after_url_dedup": 0, "after_simhash": 0, "after_brand_safety": 0 }
}
```

**Dates via `chrono`** (`AGENTS.md` rule 12: all calendar/UTC math goes through `chrono`; no hand-rolled calendar code). **Reproducibility:** `MockProvider` reads checked-in fixtures so the daily brief test is deterministic and needs no network; real providers are opt-in and credential-free in code/tests (rule 20).

## 2. Clean-room asset policy (non-negotiable)

`AGENTS.md` rules 23–26 and `docs/architecture.md` "Attribution" apply to every B-roll clip, still, SFX file and font:

- Every asset is our own work or allowed by `standards/clean-room.md`; provenance recorded in `X.attribution` sidecar **and** a row in `ATTRIBUTION.md`; `cargo xtask assets` checks both.
- Do not copy another product's code, assets or wording; do not read GPL/LGPL/AGPL source.
- Prefer **synthetic/generated assets** (`cargo xtask fixtures` into gitignored `target/fixtures/`; code-drawn assets in `crates/media`/`crates/render`) for all tests. Never commit large real-file corpora (`AGENTS.md` "Corpora and fixtures").
- Fonts live in `storytold/craft-fonts`, never here (rule 25).
- Any new dependency's licence must be on `standards/licences.md` or approved by a merged RFC (rule 26).

### Licensing ledger

`crates/ai-media` maintains a typed `AssetLicenseRecord`:

```json
{
  "asset_id": "asset_0001",
  "uri": "media/broll/...",
  "sha256": "<hex>",
  "license": "CC0-1.0",
  "source": "internal-generated",
  "attribution_required": false,
  "attribution_text": "",
  "sidecar": "media/broll/....attribution",
  "attribution_row_present": true,
  "approved_for_use": true
}
```

**Hard gate:** an `audio_duck`/B-roll placement op referencing an asset with `approved_for_use == false`, missing sidecar, or missing `ATTRIBUTION.md` row fails with `E_ASSET_MISSING` / `E_POLICY` — quarantining the job. There is no silent stock-footage fallback and no "we'll attribute later" state.

## 3. Semantic B-roll ranking & aspect-ratio fit

1. **Candidate generation** from the approved ledger filtered by `profile.aspect`, keyword/topic tags, and `duration_ticks` compatible with the target slot.
2. **Ranking** (deterministic scoring over metadata + `Signals`): `score = 0.4·topic_match + 0.3·freshness + 0.2·visual_fit + 0.1·license_preference`, with ties broken by `asset_id`. No unapproved network fetch inside this step.
3. **Aspect fit** uses FilmCraft's verified rules (`docs/architecture.md` §5 "Pixel aspect ratio"): `project::checked_par`, `project::sane_par`, `project::conformed_size`, `clip.interpretFootage` (`clip.interpretFootage {pixelAspect}`), `SequenceSettings::par`, and `clip.scaleToFrameSize` / `clip.fitToFrame` / `clip.fillFrame` (`clip_ops.rs:252`, `commands.rs:2938`). For 9:16 from a 16:9 source, prefer centre-crop with face-region protection (from caption/speaker metadata) over stretch; never distort PAR.
4. **Placement caps (anti-spam):** max `K` B-roll placements per minute (preset-driven, e.g. `short_retention` ≤ 3/min, `long_educational` ≤ 1/min) and min gap between placements; SFX capped similarly. Caps are enforced by `ai-edl::validate` so an LLM cannot spam cuts.
5. **Opacity/transitions:** use existing `effects.apply` / `effects.setParam` and `Transition` definitions from `project::effect::effect_defs()`; never introduce a new effect without a craft-libs RFC (rule 9).

## 4. Voice-aware BGM ducking (reuse `audio-dsp::ducking`)

```text
voice PCM ──► ducking::envelope_db(channels, sample_rate, hop_s, window_s)
          ──► ducking::activity(env_db, hop_s, threshold_db, min_on_s, bridge_s)
          ──► ducking::duck_keyframes(regions, clip_start_s, clip_end_s, base_db, reduce_db, fade_s)
          ──► Tick conversion (FrameRate::snap(Tick::from_seconds_f64))
          ──► mixer.setKeyframe {"strip": "A2", "keys": [[ticks, db], ...]}
```

- `sensitivity_threshold_db(sensitivity)` maps preset sensitivity to `threshold_db`.
- `duck_keyframes` returns `(f64, f64)` seconds; convert to `Tick` once and batch into `mixer.setKeyframe` `keys` respecting `MAX_SET_KEYS` (`crates/engine/src/mixer.rs:1012-1032`).
- **Headroom assertion:** after ducking, `ai-qa` measures voice `LoudnessSummary` and verifies `music_level_during_voice <= voice_level - required_headroom_db` (preset policy, e.g. 12 dB) and `true_peak_dbtp <= qa_policy.max_true_peak_dbtp`. If peak-limited normalisation sacrifices the target, log `LOUDNESS_PEAK_LIMITED` (document 03 §5).
- Never couple envelope computation into the real-time mixer/render loop; it is a pre-pass signal (document 03).

## 4a. Brand-safety and freshness policy detail

Brand-safety filter `b ∈ [0, 1]` is a weighted sum of typed, explainable categories stored in `DailyBriefBundle` (never a free-form LLM "feels risky" flag):

| Category | Weight | Example rejection trigger |
|---|---|---|
| Unverified medical/financial claim | 0.35 | Claim without a cited primary source in candidate metadata |
| Trademark / competitor comparison | 0.25 | Unlicensed brand mark or disparaging angle (`AGENTS.md` rule 22 naming policy) |
| Sensitive event / privacy | 0.25 | Private individual identifiable without consent |
| Asset provenance uncertainty | 0.15 | Missing licence or sidecar |

Freshness decay `λ` is chosen by content class recorded in config (`news 0.06/h`, `release 0.03/h`, `evergreen 0.01/h`), using `chrono::DateTime<Utc>` for all timestamp arithmetic (`AGENTS.md` rule 12). Dedup combines canonical-URL hash + SimHash of title/angle (threshold in config) + a 14-day used-topic ledger. Explanations (`rejected_reason`, `dedup_match_id`) are stored so a human reviewer can audit why a candidate disappeared.

## 4b. Approval queue contract

```json
{
  "kind": "ai-approval-request",
  "schema_version": "1.0.0",
  "candidate_id": "cand_001",
  "daily_brief_digest": "<sha256>",
  "estimated_cost_usd": null,
  "requested_actions": ["draft_hook_brief", "dry_run_only"],
  "explicitly_not_requested": ["render", "publish", "spend_money"],
  "human_decision": "pending",
  "decided_by": null,
  "decided_at": null
}
```

The approval queue is a local, file-backed state machine under the configured write root; it has **no external notification/publish side effect** without explicit human approval (`AGENTS.md` rule 4). `estimated_cost_usd` is `null` until a provider pricing table is configured; it is never guessed.

## 4c. B-roll slot placement math

A slot is a half-open `[start_ticks, end_ticks)` where `start_ticks` is snapped to a sentence boundary from `filmcraft_edit::transcript::paragraphs` and `end_ticks <= slot.start + preset.max_broll_ticks`, clamped to the next speech segment. Placement checks, in order:
1. `asset.approved_for_use == true`, sidecar exists, `ATTRIBUTION.md` row exists (`E_ASSET_MISSING` otherwise).
2. `asset.duration_ticks >= (end_ticks − start_ticks)`; otherwise reject — **no speed-stretch or freeze invented silently**.
3. Display aspect after `project::conformed_size` matches `profile.aspect` within one frame tolerance (`Q_ASPECT`).
4. Running count in any 60 s window `<= preset.max_broll_per_minute` and gap from previous placement `>= preset.min_broll_gap_ticks` (`E_POLICY`).
5. Duck envelope recomputed over the final voice and bed tracks via `audio_dsp::ducking::duck_keyframes`, converted to `Tick`, chunked into `mixer.setKeyframe` `keys` of at most `MAX_SET_KEYS` (`crates/engine/src/mixer.rs:1012`).

## 5. Exit gate & test matrix (Phase 7)

| Test | Assertion |
|---|---|
| `unlicensed_asset_is_quarantined` | Ledger entry with `approved_for_use:false` → `E_ASSET_MISSING`; no command emitted |
| `sidecar_and_attribution_row_required` | `cargo xtask assets` passes with synthetic fixture + sidecar + `ATTRIBUTION.md` row |
| `aspect_fit_never_stretches_par` | Resulting `conformed_size` preserves source display aspect within one frame tolerance |
| `ducking_headroom_verified` | Rendered synthetic mix satisfies headroom relation and true-peak ceiling |
| `placement_cap_enforced` | EDL with K+1 B-roll ops/min rejected with `E_POLICY` |
| `mock_provider_daily_brief_deterministic` | Same fixture date + providers → identical canonical `DailyBriefBundle` digest |
| `no_network_in_unit_tests` | `MockProvider` only; no real HTTP in `cargo nextest` |
