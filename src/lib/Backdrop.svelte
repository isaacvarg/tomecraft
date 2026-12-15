<script lang="ts">
  // The marbled, slowly melting background. A fragment shader bends noise with
  // more noise (domain warping), so the shapes flow into each other instead of
  // just sliding past. Its colours come from the --marble-* variables in app.css.
  //
  // It's kept cheap: drawn at half size, at most 30 times a second, and not at all
  // while the window is hidden. Without WebGL the still CSS blobs show instead.
  import { onMount } from "svelte";

  let { dark }: { dark: boolean } = $props();

  const SCALE = 0.5;
  const FRAME_MS = 1000 / 30;
  const FADE_MS = 450; // between themes
  const NAMES = ["milk", "lilac", "blue", "pink", "rim"] as const;

  let canvas: HTMLCanvasElement;
  let live = $state(false);
  let grain = $state("");
  let retint: (() => void) | undefined;

  const VERTEX = `#version 300 es
    in vec2 at;
    void main() { gl_Position = vec4(at, 0.0, 1.0); }`;

  const FRAGMENT = `#version 300 es
    precision highp float;
    uniform vec2 size;   // in CSS pixels, so shapes don't change with the window
    uniform float scale; // canvas pixels per CSS pixel
    uniform float time;
    uniform vec3 tint[5]; // milk, lilac, blue, pink, rim
    out vec4 color;

    vec2 hash(vec2 p) {
      vec3 q = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
      q += dot(q, q.yzx + 33.33);
      return fract((q.xx + q.yz) * q.zy) * 2.0 - 1.0;
    }
    float noise(vec2 p) {
      vec2 i = floor(p), f = p - i;
      vec2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
      return mix(
        mix(dot(hash(i), f), dot(hash(i + vec2(1, 0)), f - vec2(1, 0)), u.x),
        mix(dot(hash(i + vec2(0, 1)), f - vec2(0, 1)), dot(hash(i + vec2(1, 1)), f - vec2(1, 1)), u.x),
        u.y);
    }
    float fbm(vec2 p) {
      return noise(p) + 0.5 * noise(p * 2.03 + 17.0) + 0.22 * noise(p * 4.1 + 41.0);
    }

    void main() {
      vec2 p = (gl_FragCoord.xy / scale - 0.5 * size) / 520.0;
      float t = time * 0.035;

      vec2 warp = vec2(fbm(p + vec2(t, -0.6 * t)), fbm(p + vec2(5.2 - 0.8 * t, 1.3 + t)));
      vec2 q = p * 0.8 + 1.15 * warp;
      float h = noise(q + vec2(-0.5 * t, 0.4 * t)) + 0.3 * noise(q * 2.1 + vec2(8.3, t));

      // The shimmer under the milk: lilac running into blue and pink.
      float a = noise(p * 1.1 + 1.6 * warp.yx + vec2(3.1, -t));
      float b = noise(p * 1.4 - 1.3 * warp + vec2(t, 9.7));
      vec3 under = mix(tint[1], tint[2], smoothstep(-0.05, 0.45, a));
      under = mix(under, tint[3], smoothstep(0.0, 0.45, b));
      under = mix(under, tint[0], 0.35 * smoothstep(0.1, 0.5, noise(q * 1.7 + 21.0)));

      // Milk poured over it, with paint gathered along the edge as in watercolour.
      float edge = h - 0.02;
      float milk = smoothstep(-0.006, 0.006, edge);
      float pool = edge < 0.0 ? exp(edge * 16.0) : 0.0;
      under = mix(under, tint[4], 0.6 * pool);
      vec3 top = mix(tint[0], tint[1], 0.3 * exp(-max(edge, 0.0) * 14.0));
      color = vec4(mix(under, top, milk), 1.0);
    }`;

  /** The theme's marble colours as 0–1 RGB, one after another. */
  function readTints() {
    const style = getComputedStyle(document.documentElement);
    return NAMES.flatMap((name) => {
      const hex = parseInt(style.getPropertyValue(`--marble-${name}`).trim().slice(1), 16);
      return [(hex >> 16) & 255, (hex >> 8) & 255, hex & 255].map((v) => v / 255);
    });
  }

  function compile(gl: WebGL2RenderingContext) {
    const program = gl.createProgram();
    for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
      const shader = gl.createShader(type);
      if (!shader) return null;
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (gl.getProgramParameter(program, gl.LINK_STATUS)) return program;
    console.warn("backdrop shader:", gl.getProgramInfoLog(program));
    return null;
  }

  /** A small tile of paper grain, made once. */
  function makeGrain() {
    const tile = document.createElement("canvas");
    tile.width = tile.height = 192;
    const ctx = tile.getContext("2d");
    if (!ctx) return "";
    const pixels = ctx.createImageData(tile.width, tile.height);
    for (let i = 0; i < pixels.data.length; i += 4) {
      const n = Math.random() - 0.5;
      pixels.data.fill(n > 0 ? 255 : 0, i, i + 3);
      pixels.data[i + 3] = Math.abs(n) * 42;
    }
    ctx.putImageData(pixels, 0, 0);
    return `url(${tile.toDataURL()})`;
  }

  onMount(() => {
    grain = makeGrain();

    const gl = canvas.getContext("webgl2", { alpha: false, antialias: false, depth: false, powerPreference: "low-power" });
    const program = gl && compile(gl);
    if (!gl || !program) return;

    gl.useProgram(program);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const at = gl.getAttribLocation(program, "at");
    gl.enableVertexAttribArray(at);
    gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
    const uniform = (name: string) => gl.getUniformLocation(program, name);
    const [uSize, uScale, uTime, uTint] = ["size", "scale", "time", "tint"].map(uniform);

    const still = window.matchMedia("(prefers-reduced-motion: reduce)");
    let frame = 0;
    let last = 0;
    let clock = Math.random() * 600; // seconds; a different marbling each launch
    let tints = readTints();
    let from = tints;
    let to = tints;
    let fadeStart = -Infinity;

    function draw(now: number) {
      const k = still.matches ? 1 : Math.min(1, (now - fadeStart) / FADE_MS);
      tints = to.map((v, i) => from[i] + (v - from[i]) * k);
      gl!.uniform2f(uSize, canvas.clientWidth, canvas.clientHeight);
      gl!.uniform1f(uScale, SCALE);
      gl!.uniform1f(uTime, clock);
      gl!.uniform3fv(uTint, tints);
      gl!.drawArrays(gl!.TRIANGLES, 0, 3);
    }

    function loop(now: number) {
      frame = requestAnimationFrame(loop);
      const passed = now - last;
      if (passed < FRAME_MS - 2) return;
      last = now;
      clock += Math.min(passed, 100) / 1000; // no jump after a pause
      draw(now);
    }

    /** Run the loop, or draw a single frame when motion is turned off. */
    function start() {
      cancelAnimationFrame(frame);
      if (gl!.isContextLost() || document.hidden) return;
      if (still.matches) draw(performance.now());
      else frame = requestAnimationFrame(loop);
    }

    function resize() {
      canvas.width = Math.max(1, Math.round(canvas.clientWidth * SCALE));
      canvas.height = Math.max(1, Math.round(canvas.clientHeight * SCALE));
      gl!.viewport(0, 0, canvas.width, canvas.height);
      if (!gl!.isContextLost()) draw(performance.now());
    }

    function lost() {
      cancelAnimationFrame(frame);
      live = false;
    }

    retint = () => {
      from = tints;
      to = readTints();
      fadeStart = performance.now();
      if (still.matches) start();
    };

    const observer = new ResizeObserver(resize);
    observer.observe(canvas);
    document.addEventListener("visibilitychange", start);
    still.addEventListener("change", start);
    canvas.addEventListener("webglcontextlost", lost);
    resize();
    start();
    live = true;

    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      document.removeEventListener("visibilitychange", start);
      still.removeEventListener("change", start);
      canvas.removeEventListener("webglcontextlost", lost);
      retint = undefined;
    };
  });

  // Runs after App has put the theme on <html> (see $effect.pre there).
  $effect(() => {
    void dark;
    retint?.();
  });
</script>

<div class="backdrop" aria-hidden="true">
  {#if !live}
    <div class="blob b1"></div>
    <div class="blob b2"></div>
    <div class="blob b3"></div>
  {/if}
  <canvas bind:this={canvas} class:live></canvas>
  <div class="grain" style:background-image={grain}></div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; overflow: hidden; z-index: 0; pointer-events: none; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; visibility: hidden; }
  canvas.live { visibility: visible; }
  .grain { position: absolute; inset: 0; }

  .blob { position: absolute; background: var(--blob-1); }
  .b1 { width: 620px; height: 480px; left: -140px; top: 260px; border-radius: 58% 42% 55% 45%; }
  .b2 { width: 540px; height: 420px; right: -120px; top: -120px; border-radius: 45% 55% 40% 60%; background: var(--blob-2); }
  .b3 { width: 460px; height: 360px; right: 180px; bottom: -160px; border-radius: 50% 50% 38% 62%; }
</style>
