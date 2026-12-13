# `PixelMagic`

`PixelMagic` is an official `Galaxy` in the `nuis` standard-library family.

Its role is to hold the image-processing and texture-resource side of the
heterogeneous stack without forcing those semantics into `ns-nova` itself.

Target character:

* GPU-oriented image-processing package
* texture/resource handoff layer between host-side preprocess work and shader-facing consumption
* future home for image packet, image resource, and shader-ready sampling preparation contracts

Intended scope:

* host-side image description shaping
* narrow image packet/resource contracts
* texture/resource lowering helpers that feed shader-facing consumers
* render-plan summaries that connect filter chains, image analysis, texture
  handoff, and shader-facing consumption
* future filter/transform/image-kernel families once the frontdoor is stable

Relationship:

* `core`
  smallest semantic base
* `std`
  host/runtime helpers and preprocess scaffolding
* `pixelmagic`
  image/resource Galaxy built on top of `core + std`
* `ns-nova`
  GUI/render Galaxy that may consume `PixelMagic` contracts without becoming the image package itself

Current source-asset status:

* [PixelMagicPixels](lib/pixels.ns) reads the dimensions and raster offset
  of a canonical RGB8 P6 session snapshot. It validates the exact payload
  before sampling or exposing source rows. The [ns-nova crop and preview
  example](../../examples/projects/domains/ns_nova_image_showcase/README.md)
  uses the original row stride for a source-pixel rectangle (80x60 by
  default). `crop_size` builds its bounded canonical P6 prefix;
  `saved_ppm_sized_crop` validates the rectangle and `fill_sized_preview`
  keeps the default 32x24 RGBA8 storage. Use
  `fill_preview_grid(pixels, zoom, x, y, size, flip_x, grid_w, grid_h)`
  for a different destination. Each axis must be in 1..2048 and the buffer
  must hold exactly `grid_w * grid_h` elements. Invalid inputs return false
  before any writes. Mirroring reverses sampled columns, not source rows.
  This CPU limit does not override the [strict draw budget](../../docs/reference/nuis-native-ns-nova-image-showcase.md#reflected-fragment-bindings)
  of 1024 elements for a frame-local snapshot.
  If a callback already read the current snapshot with `saved_ppm_header`,
  it can pass that header to `sized_crop_rows` to compute the same descriptor
  without parsing the file again. Do not reuse a header across input changes.
* `PixelMagic` is now a checked-in stdlib package skeleton through
  [module.toml](module.toml)
* the current first auto-injectable library module is
  [lib/image_contracts.ns](lib/image_contracts.ns)
  which exposes a small `PixelMagicContracts` helper surface for project-level `galaxy = ["pixelmagic=workspace"]` resolution
* `PixelMagic` now also exposes an auto-injectable shader-side library module
  through
  [lib/shader_contracts.ns](lib/shader_contracts.ns),
  so project galaxy resolution can surface a canonical `PixelMagicSurfaceContracts`
  shader profile alongside the CPU helper layer
* `PixelMagic` now also ships checked-in official shader demo surfaces through
  [lib/packet_bridge_surface.ns](lib/packet_bridge_surface.ns),
  [lib/render_surface.ns](lib/render_surface.ns),
  [lib/texture_surface.ns](lib/texture_surface.ns),
  and
  [lib/pipeline_surface.ns](lib/pipeline_surface.ns),
  so the domain demos can consume stdlib-owned shader profiles instead of
  carrying project-local `surface_shader.ns` copies
* `PixelMagicRenderSurface` now declares a group-zero, slot-two fragment
  `vec4<f32>` tint. Supply four finite f32 values with
  `shader_uniform_binding(2, tint)` in the optional fifth `BindingSet` operand of
  `shader_draw_instanced`. A white `(1.0, 1.0, 1.0, 1.0)` tint preserves the prior
  surface colors. The NS Nova showcase verifies real M2 upload and identity-bound
  replay; general textures and non-Metal resource parity remain open
* [lib/pixels.ns](lib/pixels.ns) generates checked packed RGBA8 checkerboards in
  Nuis-owned buffers. Invalid dimensions, tile sizes, phases, and ranges return
  false before writing. The bounded range helper now uses nested strict unit-step
  row/pixel `while` loops, with composed Nuis coordinate/color helpers, checked scalar
  division/remainder and guarded red-pixel `continue`/blue-fallthrough writes
  through private YIR helpers. Conditions are snapshotted once;
  the unselected arm returns before any branch-local access or arithmetic.
  Scalar helpers remain real ordered `call_i64`/`call_bool` functions under shared
  callback fuel, not a generator-specific intrinsic. Imported private helpers keep
  their module scope without expanding the public API. The color helper rejects
  invalid inputs through typed early-return guards before coordinate division;
  phase zero returns its base color while phase one inverts it. Source-helper
  branches use shared continuations, not speculative arithmetic.
  `fill_checkerboard_region_stats` returns `CheckerboardStats { red_count, checksum }`
  using two carried i64 accumulators during the fill. Red count updates inside
  the red-pixel write branch, which updates checksum and explicitly steps before
  `continue`. That exit skips the blue write and its checksum update; blue pixels
  preserve the incoming red count. The checksum is a sum of
  packed pixel values, not a cryptographic digest. Invalid input returns `(-1, 0)`
  before writes; an empty range returns `(0, 0)`. The red-count and boolean fill
  APIs delegate and remain compatible. Native/reference regressions compare every
  pixel, red count and sum for both phases, partial and empty ranges. Native
  multi-carry returns currently allocate/release an aggregate per iteration; general
  multi-state branch returns also use aggregate storage. This is not general
  unbounded-loop or arbitrary loop-carry support. Private scalar row-range helpers
  clamp partial first/last rows; empty ranges return before any loop. Inner counters
  reset per row while both totals return through existing scoped-call state. The
  private continue flag resets per pixel and cannot escape into the row or result.
  `recolor_run(pixels, start, end, expected, replacement)` replaces only the
  matching prefix of a linear half-open range, stopping before the first different
  pixel with a real guarded `break`. `PixelRunStats { end, written, checksum }`
  reports the stop index, number of writes and sum of replacement pixels. Equal
  colors still count as writes. Invalid bounds or non-u32 color parameters return
  `(-1, 0, 0)` before any write, including on empty ranges; valid empty ranges
  return `(start, 0, 0)`. The 4,194,304-element cap keeps the sum within i64.
  Native/reference tests cover 22 cases, exact statistics, unchanged suffixes and
  write counts. This is a CPU buffer operation, not a flood fill or a GPU kernel.
* [PixelMagicPreview](lib/preview_edits.ns) is a pure CPU edit model.
  Start with `PixelMagicPreview.initial()`, then pass that value and a
  `PreviewAction` to `PixelMagicPreview.apply`. The result carries the
  current filter and one undo slot. Disabled or saturated cutoff edits do
  not overwrite history, and undo does not create redo. The model owns no
  pixels, window, keyboard bindings or renderer. The
  [native CPU client](../../scripts/bootstrap/fixtures/preview_edits/main.ns)
  exercises the same threshold and undo sequence as the showcase.
* [lib/image_surface.ns](lib/image_surface.ns) declares the default 32x24
  grid once. With `use shader PixelMagicImageSurface;`, the CPU reads
  `PixelMagicImageSurface.GRID_WIDTH` and `PixelMagicImageSurface.GRID_HEIGHT`
  for allocation and sampling. These must be public module-level
  `const NAME: i64` literals, not profile locals or computed expressions.
  In inline WGSL, `nuis_const(GRID_WIDTH * GRID_HEIGHT)` emits the array count;
  `nuis_const(GRID_WIDTH, u32)` emits the row stride and the `f32` form
  scales UVs. Only a single name or a product of two names is accepted.
  Grid values must fit a positive u32 and float conversions must be exact.
  For bindings use a single name: `binding(0, nuis_const(UNIFORM_SLOT, slot))`
  and `shader_uniform_binding(PixelMagicImageSurface.UNIFORM_SLOT, gpu_packet)`
  refer to the same declaration. The `slot` form permits zero, not products.
  The same rule applies to `STORAGE_SLOT`. The strict fragment path still
  requires distinct slots in 0..30 inclusive. These forms disappear before
  YIR. Changing the dimensions or slots requires a rebuild.
  The default shader consumes one immutable 768-element u32 snapshot at
  fragment slot 3 and inverts RGB in inline WGSL. Use
  `PixelMagicContracts.image_preview_color_word(seed, grayscale)` for the
  packet's color field (fragment uniform 2, x). Bits 0..15 hold the seed;
  bit 16 selects grayscale on the inverted RGB; the alpha stamp is unchanged.
  `image_preview_speed_word(seed, threshold, cutoff)` packs uniform y: the
  low 15 bits hold the speed seed, bit 15 enables threshold, and bits 16..23
  carry the clamped 8-bit cutoff (zeroed when disabled). The word fits exactly
  in f32. Threshold takes precedence over grayscale and includes equality.
  All modes use the same shader pipeline and pixel upload. The
  [image showcase](../../examples/projects/domains/ns_nova_image_showcase) frees
  the original buffer before its 3,072-byte upload, verifies exact Metal pixels,
  and binds replay to the input content. `run-artifact --export-frame` executes
  this lifecycle in the compiled host with embedded YIR, without a test-only child.
  This is a fixed-array slice, not a general texture/sampler API, fully native CPU
  lowering or a standalone interactive app
* that helper surface now covers both image-op packet shaping and the first
  shader-facing packet / consumer / pipeline scoring helpers, so projects can
  depend on one stable auto-injected entry point while deeper recipe modules
  continue to evolve
* that helper surface now also covers compact filter-chain, analysis-quality,
  and texture-handoff summaries, so examples can express a fuller
  CPU-to-shader image pipeline through one stable `PixelMagicContracts` module
* the current first canonical source assets are
  [core/image_packet_recipe.ns](core/image_packet_recipe.ns)
  and
  [core/image_op_contract_recipe.ns](core/image_op_contract_recipe.ns),
  plus
  [core/image_resource_recipe.ns](core/image_resource_recipe.ns),
  and
  [core/texture_binding_recipe.ns](core/texture_binding_recipe.ns),
  and
  [core/sampling_recipe.ns](core/sampling_recipe.ns),
  plus
  [core/shader_packet_recipe.ns](core/shader_packet_recipe.ns),
  plus
  [core/shader_consumer_recipe.ns](core/shader_consumer_recipe.ns),
  plus
  [core/pixelmagic_pipeline_recipe.ns](core/pixelmagic_pipeline_recipe.ns),
  plus
  [core/render_plan_recipe.ns](core/render_plan_recipe.ns),
  plus the first image-op family:
  [core/grayscale_recipe.ns](core/grayscale_recipe.ns),
  [core/invert_recipe.ns](core/invert_recipe.ns),
  [core/threshold_recipe.ns](core/threshold_recipe.ns),
  and the next foundational filter family:
  [core/brightness_recipe.ns](core/brightness_recipe.ns),
  [core/contrast_recipe.ns](core/contrast_recipe.ns),
  [core/blur_recipe.ns](core/blur_recipe.ns),
  [core/edge_recipe.ns](core/edge_recipe.ns),
  [core/sharpen_recipe.ns](core/sharpen_recipe.ns),
  plus the first analysis family:
  [core/histogram_recipe.ns](core/histogram_recipe.ns),
  [core/image_stats_recipe.ns](core/image_stats_recipe.ns)
* this is still an early package skeleton, not yet a full crate-style auto-imported library

Current first responsibility:

* make the image-resource handoff explicit
* establish a canonical `PixelMagicImagePacket` shape
* establish a first actually auto-injectable `PixelMagicContracts` helper module
* establish a canonical `PixelMagicImageOpProfile` shape
* establish a canonical `PixelMagicImageOpSummary` shape
* establish a canonical `PixelMagicImageResource` shape
* establish a canonical `PixelMagicTextureBinding` shape
* establish a canonical `PixelMagicSampleIntent` shape
* establish a canonical `PixelMagicShaderPacket` shape
* establish a canonical `PixelMagicShaderConsumer` shape
* establish a canonical `PixelMagic` project-shaped pipeline recipe
* establish a canonical render-plan summary that ties filter chains,
  analysis, texture handoff, and shader consumption into one CPU-visible
  contract
* establish the first checked-in image-op family for grayscale / invert / threshold style work
* establish the next checked-in filter family for brightness / contrast / blur / edge / sharpen style work
* establish the first checked-in image-analysis family for histogram / image-stats style work
* establish one explicit shared image-op contract that all checked-in filter recipes can align to
* provide a stable checked-in bridge from host-preprocessed image description to shader-facing resource metadata
* provide first reusable helper totals for chained filters, image analysis
  quality, and texture handoff scoring
* persist shape/hash-bound raw `gray8` data plus invert and chained-threshold
  expected outputs, then execute both upload/dispatch/readback paths through a
  generic registered Metal unary runner with exact comparisons
* own `nuis.pixelmagic` registration of gray8 shape, payload, two-kernel
  collection, and persistence metadata through the provider-neutral
  `nuis-device-sample-input-registration-v1` table; std only supplies the host
  preprocessing evidence and does not construct image requests
* own the checked-in
  [gray8-invert-threshold.nspf](provider-plans/gray8-invert-threshold.nspf)
  through `nuis-pixelmagic-filter-plan-v1`; the plan declares input bytes,
  ordered stages, scalar bindings, expected outputs, and dependency references,
  while its AOT parser derives only provider-neutral request contracts
* declare a `nuis-pixelmagic-filter-plan-catalog-v1` in `module.toml`, with the
  two-stage graph as the deterministic default and
  [gray8-threshold.nspf](provider-plans/gray8-threshold.nspf) as a second
  independently validated package plan
* consume optional `nuis.pixelmagic:filter-plan=<declared-plan-id>` requests
  carried by the generic `nuis-artifact-provider-metadata-v1` table; the
  compiler and provider registry preserve opaque entries, while PixelMagic
  alone authorizes the requested catalog identity
* consume trace-projected requests from the generic
  `nuis-artifact-provider-metadata-scope-v1` envelope, allowing one artifact
  metadata table to select different plans for different domain/trace pairs
  while legacy unscoped entries remain global
* execute both catalog entries in official native fixtures: the existing
  dependency graph retains two exact outputs and one GLM/time-bound transfer,
  while `pixelmagic_threshold_provider_demo` runs threshold-only as one Metal
  request with output `[0,0,15,15]` and zero dependency edges
* connect invert to threshold through package-authored provider dependency,
  input-binding, GLM ownership, and clock evidence while Nsdb remains unaware of
  PixelMagic operation names
* participate in the persistent Nuis worker route through a registered Metal
  provider/adapter/operation identity, worker-issued dispatch permit, inherited
  input carrier, verified output carrier, and graph-close release evidence

Current early-beta execution boundary:

* real Metal upload, dispatch, and readback are regression-backed on supported
  Apple hosts
* the Nuis worker owns lifecycle, request ingress, and operation authorization
* the Metal ABI runner remains a thin registered platform adapter
* moving the actual adapter invocation and output-carrier creation behind a
  provider-neutral worker execution capsule is the next closure step

Current official surface registry:

* `contract.pixelmagic.image-resource-shaping.v1`
* `contract.pixelmagic.texture-handoff.v1`
* `contract.pixelmagic.shader-facing-image-prep.v1`
* `contract.pixelmagic.render-plan.v1`
* `contract.pixelmagic.provider-sample-input-registration.v1`
* `contract.pixelmagic.filter-plan.v1`
* `surface.pixelmagic.shader.contracts.v1`
* `surface.pixelmagic.shader.packet-bridge.v1`
* `surface.pixelmagic.shader.render.v1`
* `surface.pixelmagic.shader.texture.v1`
* `surface.pixelmagic.shader.pipeline.v1`

See also:

* [core/README.md](core/README.md)
* [pixelmagic-mainline-contract.md](../../docs/reference/pixelmagic-mainline-contract.md)
* [galaxy-frontdoor-prep-sketch.md](../../docs/reference/galaxy-frontdoor-prep-sketch.md)
* [galaxy-texture-handoff-contract.md](../../docs/reference/galaxy-texture-handoff-contract.md)
