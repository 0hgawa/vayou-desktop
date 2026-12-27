<script lang="ts">
  import { setBrightness, setContrast, setSaturation, setVideoZoom, resetVideoZoomPan } from "$lib/bindings/video";
  import { setAudioNormalization, setAudioEqualizer, resetAudioEqualizer } from "$lib/bindings/audio-fx";
  import { invoke } from "@tauri-apps/api/core";
  import { settings, subFonts } from "$lib/stores/settings.svelte";
  import { keybindings, KeybindingsStore } from "$lib/stores/keybindings.svelte";
  import { t, setLocale } from "$lib/i18n/index.svelte";
  import { ICONS } from "$lib/icons";
  import SettingRow from "./SettingRow.svelte";
  import OptionsDialog from "./OptionsDialog.svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import { checkUpdate, installUpdate, relaunchApp, openReleasePage, type UpdateInfo } from "$lib/bindings/update";

  type Tab = "general" | "video" | "audio" | "subtitles" | "shortcuts" | "about";
  type Dialog = null | "language" | "speed" | "font" | "audioLang" | "subLang" | "subEncoding" | "wheelAction";

  let { visible = $bindable(false) }: { visible: boolean } = $props();
  let tab = $state<Tab>("general");
  /** Subtitle style lives on its own page inside the Subtitles tab. That tab
   * carried eleven rows where every other one has three or four, which pinned
   * the dialog at its height cap and left it scrolling while the rest sat well
   * inside. The split follows the "Style" heading that already separated the
   * two halves. */
  let styleSubPage = $state(false);
  let dialog = $state<Dialog>(null);
  let rebinding = $state<string | null>(null);

  // Video state (mirrors mpv, not persisted)
  let brightness = $state(0);
  let contrast = $state(0);
  let saturation = $state(0);
  let zoom = $state(0);

  // Audio state (mirrors mpv)
  let normEnabled = $state(false);
  let eqBands = $state([0, 0, 0, 0, 0]);
  const eqLabels = ["60Hz", "230Hz", "910Hz", "3.6kHz", "14kHz"];
  const eqPresets: Record<string, number[]> = {
    Flat: [0, 0, 0, 0, 0],
    Bass: [8, 5, 0, 0, 0],
    Treble: [0, 0, 0, 4, 8],
    Vocal: [-2, 0, 4, 4, 0],
    Rock: [4, 2, -1, 2, 4],
  };
  // The preset matching the current bands (lights up its pill); null when the
  // user has dragged the sliders to a custom curve.
  const activePreset = $derived(
    Object.keys(eqPresets).find((name) => eqPresets[name].every((v, i) => v === eqBands[i])) ?? null,
  );

  const speeds = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 3.0, 4.0];
  const languages: Record<string, string> = {
    en: "English", pt: "Português", es: "Español", fr: "Français",
    de: "Deutsch", it: "Italiano", ja: "日本語", ko: "한국어",
    zh: "中文", ru: "Русский", ar: "العربية", hi: "हिन्दी",
  };

  // Common subtitle encodings (mpv `sub-codepage`). Empty = auto-detect.
  const subEncodings: Array<[string, string]> = [
    ["utf-8", "UTF-8"],
    ["cp1252", "Western (Windows-1252)"],
    ["iso-8859-1", "Western (ISO-8859-1)"],
    ["cp1251", "Cyrillic (Windows-1251)"],
    ["iso-8859-2", "Central European (ISO-8859-2)"],
    ["gbk", "Chinese Simplified (GBK)"],
    ["big5", "Chinese Traditional (Big5)"],
    ["shift-jis", "Japanese (Shift-JIS)"],
    ["euc-kr", "Korean (EUC-KR)"],
  ];

  // ISO 639-2 codes for mpv alang/slang preference matching.
  // Empty code = automatic (let mpv pick).
  const trackLanguages: Array<[string, string]> = [
    ["eng", "English"],
    ["por", "Português"],
    ["spa", "Español"],
    ["fre", "Français"],
    ["ger", "Deutsch"],
    ["ita", "Italiano"],
    ["jpn", "日本語"],
    ["kor", "한국어"],
    ["chi", "中文"],
    ["rus", "Русский"],
    ["ara", "العربية"],
    ["hin", "हिन्दी"],
  ];

  const categories: { id: Tab; get label(): string; icon: string }[] = [
    { id: "general", get label() { return t().general; }, icon: ICONS.tune },
    { id: "video", get label() { return t().video; }, icon: ICONS.movie },
    { id: "audio", get label() { return t().audio; }, icon: ICONS.graphicEq },
    { id: "subtitles", get label() { return t().subtitles; }, icon: ICONS.subtitles },
    { id: "shortcuts", get label() { return t().shortcuts; }, icon: ICONS.keyboard },
    { id: "about", get label() { return t().about; }, icon: ICONS.info },
  ];

  const languageOptions = $derived(
    Object.entries(languages).map(([value, label]) => ({ value, label }))
  );
  const speedOptions = $derived(
    speeds.map((s) => ({ value: s, label: `${s}x` }))
  );
  const fontOptions = $derived(
    subFonts.map((f) => ({ value: f, label: f, style: `font-family:'${f}'` }))
  );
  const trackLangOptions = $derived([
    { value: "", label: t().auto },
    ...trackLanguages.map(([value, label]) => ({ value, label })),
  ]);
  const subEncodingOptions = $derived([
    { value: "", label: t().auto },
    ...subEncodings.map(([value, label]) => ({ value, label })),
  ]);

  function setSubEncoding(code: string) {
    settings.subtitleEncoding = code;
    settings.save();
    invoke("set_mpv_property", {
      name: "sub-codepage",
      value: code || "auto",
    })
      .then(() => invoke("mpv_command", { args: ["sub-reload"] }))
      .catch(() => {});
  }
  function subEncodingDisplay(code: string): string {
    if (!code) return t().auto;
    return subEncodings.find(([c]) => c === code)?.[1] ?? code;
  }

  function setPreferredAudio(code: string) {
    settings.preferredAudioLang = code;
    settings.save();
    invoke("set_mpv_property", { name: "alang", value: code }).catch(() => {});
  }
  function setPreferredSub(code: string) {
    settings.preferredSubtitleLang = code;
    settings.save();
    invoke("set_mpv_property", { name: "slang", value: code }).catch(() => {});
  }
  function langDisplay(code: string): string {
    if (!code) return t().auto;
    return trackLanguages.find(([c]) => c === code)?.[1] ?? code;
  }

  function setLang(code: string) {
    settings.language = code;
    setLocale(code);
    settings.save();
  }
  function resetVideo() {
    brightness = 0; contrast = 0; saturation = 0; zoom = 0;
    setBrightness(0); setContrast(0); setSaturation(0); resetVideoZoomPan();
  }
  function applyEq() {
    if (settings.equalizerEnabled) setAudioEqualizer(eqBands).catch(() => {});
  }
  function resetEq() { eqBands = [0, 0, 0, 0, 0]; resetAudioEqualizer(); }
  function setPreset(name: string) { eqBands = [...eqPresets[name]]; applyEq(); }
  function toggleEq() {
    settings.equalizerEnabled = !settings.equalizerEnabled;
    settings.save();
    if (settings.equalizerEnabled) {
      setAudioEqualizer(eqBands).catch(() => {});
    } else {
      resetAudioEqualizer();
    }
  }

  function resetAll() {
    settings.resetAll();
    resetVideo();
    normEnabled = false;
    resetEq();
    setAudioNormalization(false);
  }

  // About tab: app version + signed self-update.
  let appVersion = $state("");
  getVersion().then((v) => (appVersion = v));

  // Update status: 0 idle · 1 checking · 2 latest · 3 available · 4 failed · 5 installing · 6 installed
  let updateStatus = $state(0);
  let updateDetail = $state("");
  let pendingUpdate: UpdateInfo | null = null;

  async function checkUpdates() {
    updateStatus = 1;
    try {
      const info = await checkUpdate();
      if (info) { pendingUpdate = info; updateDetail = info.version; updateStatus = 3; }
      else updateStatus = 2;
    } catch (e) { updateDetail = String(e); updateStatus = 4; }
  }
  async function applyUpdate() {
    if (!pendingUpdate) return;
    updateStatus = 5;
    try { await installUpdate(pendingUpdate); updateStatus = 6; }
    catch (e) { updateDetail = String(e); updateStatus = 4; }
  }
  function updateAction() {
    if (updateStatus === 6) relaunchApp();
    else if (updateStatus === 3) applyUpdate();
    else if (updateStatus !== 1 && updateStatus !== 5) checkUpdates();
  }

  // Reset buttons run instantly and confirm in place: the clicked button briefly
  // shows a check (keyed by `resetDoneKey`), so a reset that changes nothing
  // still reads as "done".
  let resetDoneKey = $state<string | null>(null);
  let resetTimer: ReturnType<typeof setTimeout> | null = null;
  function doReset(key: string, action: () => void) {
    action();
    resetDoneKey = key;
    if (resetTimer) clearTimeout(resetTimer);
    resetTimer = setTimeout(() => (resetDoneKey = null), 800);
  }

  function handleRebind(e: KeyboardEvent) {
    if (!rebinding) return;
    e.preventDefault(); e.stopPropagation();
    if (e.key === "Escape") { rebinding = null; return; }
    const parts: string[] = [];
    if (e.ctrlKey) parts.push("Ctrl");
    if (e.shiftKey) parts.push("Shift");
    if (e.altKey) parts.push("Alt");
    if (!["Control", "Shift", "Alt"].includes(e.key)) parts.push(e.key === " " ? "Space" : e.key);
    if (parts.length === 0) return;
    keybindings.setKey(rebinding, parts.join("+"));
    rebinding = null;
    settings.save();
  }

  function close() { visible = false; }

  const shortcutCategories = $derived([...new Set(keybindings.actions.map((a) => a.category))]);

  // Bipolar slider fill: returns CSS vars for the colored segment from the
  // neutral point (default 0) to the current value.
  function biStyle(v: number, min: number, max: number, neutral = 0): string {
    const pct = (n: number) => ((n - min) / (max - min)) * 100;
    const c = pct(neutral);
    const p = pct(v);
    return `--lo: ${Math.min(c, p)}%; --hi: ${Math.max(c, p)}%`;
  }
</script>

{#if visible}
  <button aria-label="Close" class="fixed inset-0 z-90 w-full h-full bg-black/40 border-none cursor-default" onclick={close}></button>

  <div
    data-panel
    role="dialog"
    tabindex="-1"
    class="fixed left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 z-91 w-[670px] min-h-[min(55vh,360px)] max-h-[min(85vh,470px)] bg-surface-container/95 backdrop-blur-md border border-white/10 rounded-lg shadow-2xl text-[13px] text-white/90 flex flex-col select-none overflow-hidden"
    onclick={(e) => e.stopPropagation()}
    onkeydown={(e) => e.key === "Escape" && close()}
  >
    <!-- Header -->
    <div class="flex items-center gap-2 px-4 h-12 shrink-0">
      {#if styleSubPage}
        <button
          onclick={() => (styleSubPage = false)}
          class="ctrl-btn w-7 h-7 -ml-1.5 shrink-0"
          aria-label={t().back}
        >
          <svg class="w-4 h-4" fill="currentColor" viewBox="0 0 24 24"><path d="M20 11H7.83l5.59-5.59L12 4l-8 8l8 8l1.41-1.41L7.83 13H20z"/></svg>
        </button>
      {/if}
      <span class="font-medium text-sm flex-1">{styleSubPage ? `${t().subtitles} · ${t().style}` : t().settings}</span>
      <button onclick={close} class="ctrl-btn w-7 h-7 text-xs shrink-0">✕</button>
    </div>

    {#snippet sectionHeader(label: string, reset: (() => void) | null)}
      <div class="flex items-center gap-3 px-4 pt-5 pb-2">
        <span class="text-[12px] uppercase tracking-wider text-white/35 font-medium shrink-0">{label}</span>
        <div class="flex-1 h-px bg-white/[0.07]"></div>
        {#if reset}
          <button
            class="text-[12px] transition-colors shrink-0 inline-flex items-center gap-1 {resetDoneKey === label ? 'text-accent' : 'text-white/40 hover:text-white/80'}"
            onclick={() => doReset(label, reset)}
          >
            {t().reset}
            {#if resetDoneKey === label}
              <svg class="w-3.5 h-3.5" fill="currentColor" viewBox="0 0 24 24">{@html ICONS.check}</svg>
            {/if}
          </button>
        {/if}
      </div>
    {/snippet}

    <div class="flex flex-1 min-h-0">
      <!-- Rail -->
      <nav class="w-[200px] py-2 px-2 shrink-0 overflow-y-auto space-y-0.5">
        {#each categories as cat}
          <button
            onclick={() => { tab = cat.id; styleSubPage = false; }}
            class="w-full flex items-center gap-3 px-3 py-2.5 text-[13px] rounded-md transition-colors hover:bg-white/8 {tab === cat.id ? 'bg-white/5 text-accent' : 'text-white/70 hover:text-white/95'}"
          >
            <svg class="w-5 h-5 shrink-0" fill="currentColor" viewBox="0 0 24 24">{@html cat.icon}</svg>
            <span class="truncate">{cat.label}</span>
          </button>
        {/each}
      </nav>

      <!-- Detail -->
      <div class="flex-1 min-w-0 overflow-y-auto">
        {#if tab === "general"}
          <SettingRow
            icon={ICONS.language}
            title={t().language}
            value={languages[settings.language]}
            onclick={() => (dialog = "language")}
          >
            {#snippet trailing()}
              <svg class="w-4 h-4 text-white/30" fill="currentColor" viewBox="0 0 24 24">{@html ICONS.chevronRight}</svg>
            {/snippet}
          </SettingRow>

          <div class="h-px bg-white/[0.06] mx-4 my-2"></div>

          <SettingRow
            icon={ICONS.speed}
            title={t().defaultSpeed}
            value="{settings.speed}x"
            onclick={() => (dialog = "speed")}
          >
            {#snippet trailing()}
              <svg class="w-4 h-4 text-white/30" fill="currentColor" viewBox="0 0 24 24">{@html ICONS.chevronRight}</svg>
            {/snippet}
          </SettingRow>

          <SettingRow
            icon={ICONS.playCircle}
            title={t().autoPlay}
            onclick={() => { settings.autoPlay = !settings.autoPlay; settings.save(); }}
          >
            {#snippet trailing()}
              <span class="vayou-switch" class:on={settings.autoPlay}></span>
            {/snippet}
          </SettingRow>

          <SettingRow
            icon={ICONS.history}
            title={t().rememberPosition}
            onclick={() => { settings.rememberPosition = !settings.rememberPosition; settings.save(); }}
          >
            {#snippet trailing()}
              <span class="vayou-switch" class:on={settings.rememberPosition}></span>
            {/snippet}
          </SettingRow>

          <SettingRow
            icon={ICONS.check}
            title={t().rememberSelections}
            onclick={() => { settings.rememberSelections = !settings.rememberSelections; settings.save(); }}
          >
            {#snippet trailing()}
              <span class="vayou-switch" class:on={settings.rememberSelections}></span>
            {/snippet}
          </SettingRow>

          <div class="h-px bg-white/[0.06] mx-4 my-2"></div>

          <SettingRow
            icon={ICONS.tune}
            title={t().wheelAction}
            value={settings.wheelAction === "frames" ? t().wheelFrames : t().volume}
            onclick={() => (dialog = "wheelAction")}
          >
            {#snippet trailing()}
              <svg class="w-4 h-4 text-white/30" fill="currentColor" viewBox="0 0 24 24">{@html ICONS.chevronRight}</svg>
            {/snippet}
          </SettingRow>

          {#if settings.wheelAction === "frames"}
            <SettingRow icon={ICONS.movie} title={t().frameJumpSize} value={String(settings.wheelFrameJump)}>
              {#snippet below()}
                <input
                  type="range" min="1" max="30" step="1"
                  value={settings.wheelFrameJump}
                  oninput={(e) => { settings.wheelFrameJump = Number((e.target as HTMLInputElement).value); settings.save(); }}
                  class="s-range w-full"
                  style="--val: {((settings.wheelFrameJump - 1) / 29) * 100}%"
                />
              {/snippet}
            </SettingRow>
          {/if}

        {:else if tab === "video"}
          {@render sectionHeader(t().color, resetVideo)}

          {#each [
            { icon: ICONS.brightness, get label() { return t().brightness; }, get: () => brightness, set: (v: number) => { brightness = v; setBrightness(v); } },
            { icon: ICONS.contrast, get label() { return t().contrast; }, get: () => contrast, set: (v: number) => { contrast = v; setContrast(v); } },
            { icon: ICONS.palette, get label() { return t().saturation; }, get: () => saturation, set: (v: number) => { saturation = v; setSaturation(v); } },
          ] as ctrl}
            <SettingRow icon={ctrl.icon} title={ctrl.label} value={String(ctrl.get())}>
              {#snippet below()}
                <input
                  type="range" min="-100" max="100"
                  value={ctrl.get()}
                  oninput={(e) => ctrl.set(Number((e.target as HTMLInputElement).value))}
                  class="s-range-bi w-full"
                  style={biStyle(ctrl.get(), -100, 100)}
                />
              {/snippet}
            </SettingRow>
          {/each}

          <SettingRow icon={ICONS.zoomIn} title={t().zoom} value={zoom.toFixed(1)}>
            {#snippet below()}
              <input
                type="range" min="-1" max="3" step="0.1"
                bind:value={zoom}
                oninput={() => setVideoZoom(zoom)}
                class="s-range-bi w-full"
                style={biStyle(zoom, -1, 3)}
              />
            {/snippet}
          </SettingRow>

        {:else if tab === "audio"}
          <SettingRow icon={ICONS.volumeUp} title={t().defaultVolume} value="{settings.volume}%">
            {#snippet below()}
              <input
                type="range" min="0" max={settings.volumeBoost ? 200 : 100}
                bind:value={settings.volume}
                oninput={() => settings.save()}
                class="s-range w-full"
                style="--val: {(settings.volume / (settings.volumeBoost ? 200 : 100)) * 100}%"
              />
            {/snippet}
          </SettingRow>

          <SettingRow
            icon={ICONS.audio}
            title={t().preferredAudio}
            value={langDisplay(settings.preferredAudioLang)}
            onclick={() => (dialog = "audioLang")}
          >
            {#snippet trailing()}
              <svg class="w-4 h-4 text-white/30" fill="currentColor" viewBox="0 0 24 24">{@html ICONS.chevronRight}</svg>
            {/snippet}
          </SettingRow>

          <SettingRow
            icon={ICONS.volumeUp}
            title={t().volumeBoost}
            value="200%"
            onclick={async () => {
              settings.volumeBoost = !settings.volumeBoost;
              settings.save();
              const max = settings.volumeBoost ? 200 : 100;
              await invoke("set_mpv_property", { name: "volume-max", value: String(max) }).catch(() => {});
              if (settings.volumeBoost && settings.volume <= 100) {
                // Bump up so the user instantly hears the boost. Without this
                // the slider just gains headroom and people think it's broken.
                settings.volume = 130;
                await invoke("set_volume", { volume: 130 }).catch(() => {});
              } else if (!settings.volumeBoost && settings.volume > 100) {
                settings.volume = 100;
                await invoke("set_volume", { volume: 100 }).catch(() => {});
              }
            }}
          >
            {#snippet trailing()}
              <span class="vayou-switch" class:on={settings.volumeBoost}></span>
            {/snippet}
          </SettingRow>

          <SettingRow
            icon={ICONS.graphicEq}
            title={t().normalization}
            onclick={() => { normEnabled = !normEnabled; setAudioNormalization(normEnabled); }}
          >
            {#snippet trailing()}
              <span class="vayou-switch" class:on={normEnabled}></span>
            {/snippet}
          </SettingRow>

          <div class="flex items-center gap-3 px-4 pt-5 pb-2">
            <span class="text-[12px] uppercase tracking-wider text-white/35 font-medium shrink-0">{t().equalizer}</span>
            <div class="flex-1 h-px bg-white/[0.07]"></div>
            <button class="vayou-switch shrink-0" class:on={settings.equalizerEnabled} onclick={toggleEq} aria-label={t().equalizer}></button>
          </div>

          {#if settings.equalizerEnabled}
            <div class="px-4 pb-2 flex items-start gap-2">
              <div class="flex-1 flex gap-1.5 flex-wrap">
                {#each Object.keys(eqPresets) as name}
                  <button class="px-2.5 py-1 rounded-md text-xs transition-colors {activePreset === name ? 'bg-accent/20 text-accent' : 'bg-white/[0.06] hover:bg-white/[0.12] text-white/70'}" onclick={() => setPreset(name)}>{name}</button>
                {/each}
              </div>
              <button
                class="text-[12px] transition-colors shrink-0 mt-1.5 inline-flex items-center gap-1 {resetDoneKey === 'eq' ? 'text-accent' : 'text-white/40 hover:text-white/80'}"
                onclick={() => doReset('eq', resetEq)}
              >
                {t().reset}
                {#if resetDoneKey === 'eq'}
                  <svg class="w-3.5 h-3.5" fill="currentColor" viewBox="0 0 24 24">{@html ICONS.check}</svg>
                {/if}
              </button>
            </div>

            <div class="px-4 pb-3 space-y-2.5">
              {#each eqLabels as label, i}
                <div class="flex items-center gap-3">
                  <span class="w-12 text-xs text-white/55 text-right shrink-0">{label}</span>
                  <input
                    type="range" min="-12" max="12" step="1"
                    bind:value={eqBands[i]}
                    oninput={applyEq}
                    class="s-range-bi flex-1"
                    style={biStyle(eqBands[i], -12, 12)}
                  />
                  <span class="w-7 text-xs text-white/55 text-right tabular-nums shrink-0">{eqBands[i] > 0 ? "+" : ""}{eqBands[i]}</span>
                </div>
              {/each}
            </div>
          {/if}

        {:else if tab === "subtitles" && !styleSubPage}
          <SettingRow
            icon={ICONS.language}
            title={t().preferredSubtitle}
            value={langDisplay(settings.preferredSubtitleLang)}
            onclick={() => (dialog = "subLang")}
          >
            {#snippet trailing()}
              <svg class="w-4 h-4 text-white/30" fill="currentColor" viewBox="0 0 24 24">{@html ICONS.chevronRight}</svg>
            {/snippet}
          </SettingRow>

          <SettingRow
            icon={ICONS.formatColorText}
            title={t().subtitleEncoding}
            value={subEncodingDisplay(settings.subtitleEncoding)}
            onclick={() => (dialog = "subEncoding")}
          >
            {#snippet trailing()}
              <svg class="w-4 h-4 text-white/30" fill="currentColor" viewBox="0 0 24 24">{@html ICONS.chevronRight}</svg>
            {/snippet}
          </SettingRow>

          <SettingRow
            icon={ICONS.subtitles}
            title={t().applyEmbeddedStyles}
            onclick={() => {
              settings.applyEmbeddedStyles = !settings.applyEmbeddedStyles;
              settings.save();
              invoke("set_mpv_property", {
                name: "sub-ass-override",
                value: settings.applyEmbeddedStyles ? "no" : "force",
              }).catch(() => {});
            }}
          >
            {#snippet trailing()}
              <span class="vayou-switch" class:on={settings.applyEmbeddedStyles}></span>
            {/snippet}
          </SettingRow>

          <SettingRow
            icon={ICONS.palette}
            title={t().style}
            value={settings.subFont}
            onclick={() => (styleSubPage = true)}
          >
            {#snippet trailing()}
              <svg class="w-4 h-4 text-white/30" fill="currentColor" viewBox="0 0 24 24">{@html ICONS.chevronRight}</svg>
            {/snippet}
          </SettingRow>

        {:else if tab === "subtitles" && styleSubPage}
          {@render sectionHeader(t().style, () => settings.resetSubStyle())}

          <SettingRow
            icon={ICONS.textFields}
            title={t().font}
            value={settings.subFont}
            onclick={() => (dialog = "font")}
          />

          <SettingRow
            icon={ICONS.formatBold}
            title={t().bold}
            onclick={() => { settings.subBold = !settings.subBold; settings.applySubStyle(); }}
          >
            {#snippet trailing()}
              <span class="vayou-switch" class:on={settings.subBold}></span>
            {/snippet}
          </SettingRow>

          <SettingRow icon={ICONS.formatSize} title={t().size} value={String(settings.subSize)}>
            {#snippet below()}
              <input
                type="range" min="10" max="100"
                bind:value={settings.subSize}
                oninput={() => settings.applySubStyle()}
                class="s-range w-full"
                style="--val: {((settings.subSize - 10) / 90) * 100}%"
              />
            {/snippet}
          </SettingRow>

          <SettingRow icon={ICONS.formatColorText} title={t().textColor} value={settings.subColor}>
            {#snippet trailing()}
              <input
                type="color"
                bind:value={settings.subColor}
                oninput={() => settings.applySubStyle()}
                class="s-color"
              />
            {/snippet}
          </SettingRow>

          <SettingRow icon={ICONS.borderColor} title={t().borderColor} value={settings.subBorderColor}>
            {#snippet trailing()}
              <input
                type="color"
                bind:value={settings.subBorderColor}
                oninput={() => settings.applySubStyle()}
                class="s-color"
              />
            {/snippet}
          </SettingRow>

          <SettingRow icon={ICONS.lineWeight} title={t().borderSize} value={String(settings.subBorderSize)}>
            {#snippet below()}
              <input
                type="range" min="0" max="5" step="0.5"
                bind:value={settings.subBorderSize}
                oninput={() => settings.applySubStyle()}
                class="s-range w-full"
                style="--val: {(settings.subBorderSize / 5) * 100}%"
              />
            {/snippet}
          </SettingRow>

          <SettingRow icon={ICONS.contrast} title={t().shadow} value={String(settings.subShadow)}>
            {#snippet below()}
              <input
                type="range" min="0" max="10"
                bind:value={settings.subShadow}
                oninput={() => settings.applySubStyle()}
                class="s-range w-full"
                style="--val: {(settings.subShadow / 10) * 100}%"
              />
            {/snippet}
          </SettingRow>

          <SettingRow icon={ICONS.alignBottom} title={t().position} value="{settings.subPosition}%">
            {#snippet below()}
              <input
                type="range" min="0" max="100"
                bind:value={settings.subPosition}
                oninput={() => settings.applySubStyle()}
                class="s-range w-full"
                style="--val: {settings.subPosition}%"
              />
            {/snippet}
          </SettingRow>

        {:else if tab === "shortcuts"}
          {#each shortcutCategories as category}
            {@render sectionHeader((t() as Record<string, string>)[category] ?? category, null)}
            {#each keybindings.actions.filter((a) => a.category === category) as action}
              <div class="flex items-center px-4 py-2.5 hover:bg-white/[0.02]">
                <span class="flex-1 text-[13px] text-white/85">{(t() as Record<string, string>)[action.i18nKey] ?? action.i18nKey}</span>
                <button
                  class="min-w-25 px-3 py-1 text-xs rounded-md transition-all text-center {rebinding === action.id ? 'bg-accent/25 text-accent ring-1 ring-accent/40' : 'bg-white/[0.06] text-white/80 hover:bg-white/[0.10]'}"
                  onclick={() => (rebinding = action.id)}
                  onkeydown={rebinding === action.id ? handleRebind : undefined}
                >
                  {rebinding === action.id ? t().pressKey : KeybindingsStore.keyLabel(keybindings.getKey(action.id))}
                </button>
              </div>
            {/each}
          {/each}
          <div class="px-4 py-3">
            <button
              class="w-full py-2 text-xs rounded-md transition-colors bg-white/[0.04] hover:bg-white/[0.08] inline-flex items-center justify-center gap-1.5 {resetDoneKey === 'shortcuts' ? 'text-accent' : 'text-white/55 hover:text-white/85'}"
              onclick={() => doReset('shortcuts', () => { keybindings.resetAll(); settings.save(); })}
            >
              {t().resetShortcuts}
              {#if resetDoneKey === 'shortcuts'}
                <svg class="w-4 h-4" fill="currentColor" viewBox="0 0 24 24">{@html ICONS.check}</svg>
              {/if}
            </button>
          </div>
        {:else if tab === "about"}
          <div class="px-4 py-4">
            <!-- App identity -->
            <div class="px-1">
              <div class="text-[22px] font-bold text-white/90 leading-tight">Vayou</div>
              <div class="text-[12px] text-white/55 mt-0.5">{t().videoPlayer}</div>
              <div class="text-[12px] text-white/35 mt-0.5">v{appVersion}</div>
            </div>

            <div class="h-px bg-white/[0.06] my-4"></div>

            <!-- Updates -->
            <div class="flex items-center gap-3 px-1">
              <div class="flex-1 min-w-0">
                <div class="text-[13px] text-white/90">{t().applicationUpdates}</div>
                <div class="text-[12px] mt-0.5 {updateStatus === 3 || updateStatus === 6 ? 'text-accent' : 'text-white/55'}">
                  {#if updateStatus === 1}{t().checkingUpdates}
                  {:else if updateStatus === 2}{t().upToDate}
                  {:else if updateStatus === 3}{t().updateAvailable} v{updateDetail}
                  {:else if updateStatus === 4}{t().updateFailed} {updateDetail}
                  {:else if updateStatus === 5}{t().downloadingUpdate}
                  {:else if updateStatus === 6}{t().updateInstalled}
                  {:else}{t().updateCheckHint}{/if}
                </div>
                {#if updateStatus === 4}
                  <button class="text-[12px] text-accent hover:underline mt-1" onclick={() => openReleasePage()}>{t().openReleasesPage}</button>
                {/if}
              </div>
              <button
                class="px-3 py-1.5 text-xs rounded-md bg-white/[0.06] hover:bg-white/[0.10] text-white/85 hover:text-white/95 transition-colors disabled:opacity-50 disabled:cursor-default shrink-0"
                disabled={updateStatus === 1 || updateStatus === 5}
                onclick={updateAction}
              >
                {#if updateStatus === 6}{t().restartNow}
                {:else if updateStatus === 3}{t().install}
                {:else if updateStatus === 5}{t().installing}
                {:else if updateStatus === 1}{t().checkingUpdates}
                {:else}{t().checkForUpdates}{/if}
              </button>
            </div>

            <div class="h-px bg-white/[0.06] my-4"></div>

            <!-- Reset -->
            <div class="flex items-center gap-3 px-1">
              <div class="flex-1 min-w-0">
                <div class="text-[13px] text-white/90">{t().restoreDefaults}</div>
                <div class="text-[12px] text-white/55 mt-0.5">{t().restoreDefaultsDesc}</div>
              </div>
              <button
                class="px-3 py-1.5 text-xs rounded-md transition-colors shrink-0 bg-white/[0.06] hover:bg-white/[0.10] inline-flex items-center gap-1.5 {resetDoneKey === 'restore' ? 'text-accent' : 'text-white/85 hover:text-white/95'}"
                onclick={() => doReset('restore', resetAll)}
              >
                {t().restoreDefaults}
                {#if resetDoneKey === 'restore'}
                  <svg class="w-4 h-4" fill="currentColor" viewBox="0 0 24 24">{@html ICONS.check}</svg>
                {/if}
              </button>
            </div>
          </div>
        {/if}
      </div>
    </div>
  </div>

  {#if dialog === "language"}
    <OptionsDialog
      title={t().language}
      options={languageOptions}
      selected={settings.language}
      onselect={setLang}
      onclose={() => (dialog = null)}
    />
  {:else if dialog === "speed"}
    <OptionsDialog
      title={t().defaultSpeed}
      options={speedOptions}
      selected={settings.speed}
      onselect={(s) => { settings.speed = s; settings.save(); }}
      onclose={() => (dialog = null)}
    />
  {:else if dialog === "font"}
    <OptionsDialog
      title={t().font}
      options={fontOptions}
      selected={settings.subFont}
      onselect={(f) => { settings.subFont = f; settings.applySubStyle(); }}
      onclose={() => (dialog = null)}
    />
  {:else if dialog === "audioLang"}
    <OptionsDialog
      title={t().preferredAudio}
      options={trackLangOptions}
      selected={settings.preferredAudioLang}
      onselect={setPreferredAudio}
      onclose={() => (dialog = null)}
    />
  {:else if dialog === "subLang"}
    <OptionsDialog
      title={t().preferredSubtitle}
      options={trackLangOptions}
      selected={settings.preferredSubtitleLang}
      onselect={setPreferredSub}
      onclose={() => (dialog = null)}
    />
  {:else if dialog === "subEncoding"}
    <OptionsDialog
      title={t().subtitleEncoding}
      options={subEncodingOptions}
      selected={settings.subtitleEncoding}
      onselect={setSubEncoding}
      onclose={() => (dialog = null)}
    />
  {:else if dialog === "wheelAction"}
    <OptionsDialog
      title={t().wheelAction}
      options={[
        { value: "volume", label: t().volume },
        { value: "frames", label: t().wheelFrames },
      ]}
      selected={settings.wheelAction}
      onselect={(v) => { settings.wheelAction = v === "frames" ? "frames" : "volume"; settings.save(); }}
      onclose={() => (dialog = null)}
    />
  {/if}
{/if}
