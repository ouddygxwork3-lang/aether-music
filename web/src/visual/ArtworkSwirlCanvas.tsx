import React, { useEffect, useRef, useState } from 'react';
import { isAppVisible, subscribeAppVisibility } from '../bridge/android';
import type { SwirlPalette } from '../types/api';
import { DEFAULT_SWIRL_PALETTE } from '../lib/wasmDsp';

interface ArtworkSwirlCanvasProps {
  palette: SwirlPalette;
  darkMode?: boolean;
  reduceMotion?: boolean;
  getAudioEnergy?: () => number;
  className?: string;
  opacity?: number;
}

const VERT_SRC = `#version 300 es
precision highp float;
out vec2 vUv;
void main() {
  // Full-screen triangle via gl_VertexID (zero VBO overhead)
  vec2 pos = vec2((gl_VertexID == 1) ? 3.0 : -1.0, (gl_VertexID == 2) ? 3.0 : -1.0);
  vUv = pos * 0.5 + 0.5;
  gl_Position = vec4(pos, 0.0, 1.0);
}
`;

// 100% clean-room open-source 3-layer organic fluid swirl fragment shader (§6.2)
const FRAG_SRC = `#version 300 es
precision highp float;

in vec2 vUv;
out vec4 fragColor;

uniform float uTime;
uniform vec2 uResolution;
uniform vec3 uColorsA[4];
uniform vec3 uColorsB[4];
uniform float uMorph;
uniform float uEnergy;
uniform float uDarkMode;

// Smooth 2D curl-like trigonometric domain warp (3 organic layers)
vec2 fluidWarp(vec2 p, float t, float energy) {
  float amp = 0.28 + 0.06 * energy;
  // Layer 1: broad sweeping swirl
  vec2 w1 = vec2(
    sin(p.y * 1.9 + t * 0.35) + 0.45 * cos(p.x * 1.3 - t * 0.24),
    cos(p.x * 1.7 - t * 0.28) + 0.45 * sin(p.y * 1.4 + t * 0.21)
  );
  p += amp * w1;

  // Layer 2: secondary rotational eddy
  float angle = 0.35 * sin(t * 0.17 + length(p) * 1.15);
  float cs = cos(angle), sn = sin(angle);
  p = mat2(cs, -sn, sn, cs) * p;
  p += 0.16 * vec2(
    sin(p.y * 2.7 - t * 0.41 + p.x * 0.9),
    cos(p.x * 2.5 + t * 0.33 - p.y * 0.8)
  );

  // Layer 3: fine liquid ribbon shimmer
  p += 0.07 * vec2(
    cos(p.x * 3.8 + p.y * 2.4 + t * 0.52),
    sin(p.y * 3.6 - p.x * 2.1 - t * 0.46)
  );
  return p;
}

float hash12(vec2 p) {
  vec3 p3 = fract(vec3(p.xyx) * 0.1031);
  p3 += dot(p3, p3.yzx + 33.33);
  return fract((p3.x + p3.y) * p3.z);
}

void main() {
  vec3 c[4];
  for (int i = 0; i < 4; i++) {
    c[i] = mix(uColorsA[i], uColorsB[i], uMorph);
  }

  vec2 aspect = vec2(uResolution.x / max(1.0, uResolution.y), 1.0);
  vec2 p = (vUv * 2.0 - 1.0) * aspect;
  float t = uTime;

  vec2 wp = fluidWarp(p, t, uEnergy);

  // 4 orbiting radial metaballs at irrational/coprime angular velocities
  float rBoost = 1.0 + 0.06 * uEnergy;
  vec2 o0 = vec2(cos(t * 0.23), sin(t * 0.19)) * 0.58 * rBoost;
  vec2 o1 = vec2(cos(-t * 0.31 + 1.7), sin(-t * 0.27 + 0.9)) * 0.66 * rBoost;
  vec2 o2 = vec2(cos(t * 0.19 + 3.4), sin(-t * 0.17 + 2.3)) * 0.62 * rBoost;
  vec2 o3 = vec2(cos(-t * 0.17 + 5.1), sin(t * 0.29 + 4.0)) * 0.54 * rBoost;

  float d0 = length(wp - o0);
  float d1 = length(wp - o1);
  float d2 = length(wp - o2);
  float d3 = length(wp - o3);

  // Softmax inverse-distance blend over deep anchor c[3]
  float w0 = exp(-d0 * 2.15);
  float w1 = exp(-d1 * 2.25) * (1.05 + 0.18 * uEnergy);
  float w2 = exp(-d2 * 2.10);
  float w3 = exp(-d3 * 1.95) + 0.24;

  float wSum = w0 + w1 + w2 + w3;
  vec3 col = (c[0] * w0 + c[1] * w1 + c[2] * w2 + c[3] * w3) / max(wSum, 0.0001);

  // Subtle luminance breathing from audio energy
  col *= (0.94 + 0.10 * uEnergy);

  // Light vs Dark readability veil
  if (uDarkMode > 0.5) {
    float vignette = mix(0.18, 0.44, clamp(1.0 - vUv.y, 0.0, 1.0));
    float edgeDark = smoothstep(0.35, 1.65, length(p)) * 0.24;
    col = mix(col, c[3] * 0.35, clamp(vignette + edgeDark, 0.0, 0.72));
  } else {
    col = mix(col, vec3(0.97, 0.97, 0.985), 0.52);
  }

  // Triangular-PDF (TPDF) 1-LSB dithering to completely eliminate 8-bit OLED banding
  float n1 = hash12(gl_FragCoord.xy + fract(t * 17.3));
  float n2 = hash12(gl_FragCoord.xy + 19.7 + fract(t * 13.1));
  float tpdf = (n1 - n2) / 255.0;
  col = clamp(col + tpdf, 0.0, 1.0);

  fragColor = vec4(col, 1.0);
}
`;

function compileShader(gl: WebGL2RenderingContext, type: number, src: string): WebGLShader | null {
  const sh = gl.createShader(type);
  if (!sh) return null;
  gl.shaderSource(sh, src);
  gl.compileShader(sh);
  if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
    gl.deleteShader(sh);
    return null;
  }
  return sh;
}

function cubicEaseOut(t: number): number {
  // Approximates cubic-bezier(0.0, 0.0, 0.3, 1.0)
  const inv = 1 - Math.max(0, Math.min(1, t));
  return 1 - inv * inv * inv;
}

export const ArtworkSwirlCanvas: React.FC<ArtworkSwirlCanvasProps> = ({
  palette = DEFAULT_SWIRL_PALETTE,
  darkMode = true,
  reduceMotion = false,
  getAudioEnergy,
  className = '',
  opacity = 1,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [fallbackMode, setFallbackMode] = useState(false);

  const colorsARef = useRef<Float32Array>(new Float32Array(palette.swirlRgb));
  const colorsBRef = useRef<Float32Array>(new Float32Array(palette.swirlRgb));
  const morphStartRef = useRef<number>(performance.now());
  const morphValRef = useRef<number>(1);
  const darkModeRef = useRef(darkMode);
  const reduceMotionRef = useRef(reduceMotion);
  const energyFnRef = useRef(getAudioEnergy);

  darkModeRef.current = darkMode;
  reduceMotionRef.current = reduceMotion;
  energyFnRef.current = getAudioEnergy;

  // Trigger smooth 900ms morph when palette changes
  useEffect(() => {
    const current = new Float32Array(12);
    const m = morphValRef.current;
    for (let i = 0; i < 12; i++) {
      current[i] = colorsARef.current[i] * (1 - m) + colorsBRef.current[i] * m;
    }
    colorsARef.current = current;
    colorsBRef.current = new Float32Array(
      palette.swirlRgb.length === 12 ? palette.swirlRgb : DEFAULT_SWIRL_PALETTE.swirlRgb
    );
    morphStartRef.current = performance.now();
    morphValRef.current = 0;
  }, [palette]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const gl = canvas.getContext('webgl2', {
      alpha: false,
      antialias: false,
      depth: false,
      stencil: false,
      powerPreference: 'low-power',
      preserveDrawingBuffer: false,
    });

    if (!gl) {
      setFallbackMode(true);
      return;
    }

    const vs = compileShader(gl, gl.VERTEX_SHADER, VERT_SRC);
    const fs = compileShader(gl, gl.FRAGMENT_SHADER, FRAG_SRC);
    if (!vs || !fs) {
      setFallbackMode(true);
      return;
    }

    const prog = gl.createProgram();
    if (!prog) {
      setFallbackMode(true);
      return;
    }
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      gl.deleteProgram(prog);
      setFallbackMode(true);
      return;
    }

    const uTime = gl.getUniformLocation(prog, 'uTime');
    const uResolution = gl.getUniformLocation(prog, 'uResolution');
    const uColorsA = gl.getUniformLocation(prog, 'uColorsA');
    const uColorsB = gl.getUniformLocation(prog, 'uColorsB');
    const uMorph = gl.getUniformLocation(prog, 'uMorph');
    const uEnergy = gl.getUniformLocation(prog, 'uEnergy');
    const uDarkMode = gl.getUniformLocation(prog, 'uDarkMode');

    const vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    gl.useProgram(prog);

    let rafId = 0;
    let simTime = 0;
    let smoothedEnergy = 0;
    let lastTs = performance.now();
    let disposed = false;

    const resize = () => {
      if (!canvas) return;
      const rect = canvas.getBoundingClientRect();
      // 0.5x resolution (dpr capped at 1.0) for silky 60fps & ultra-low GPU draw (§6.2)
      const w = Math.max(64, Math.floor(rect.width * 0.5));
      const h = Math.max(64, Math.floor(rect.height * 0.5));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }
      gl.viewport(0, 0, canvas.width, canvas.height);
    };

    resize();
    const ro = new ResizeObserver(resize);
    ro.observe(canvas);

    const handleContextLost = (e: Event) => {
      e.preventDefault();
      setFallbackMode(true);
    };
    canvas.addEventListener('webglcontextlost', handleContextLost);

    const render = (now: number) => {
      if (disposed) return;
      rafId = 0;

      const dt = Math.min(0.05, Math.max(0, (now - lastTs) / 1000));
      lastTs = now;

      const morphElapsed = (now - morphStartRef.current) / 900;
      const morph = cubicEaseOut(morphElapsed);
      morphValRef.current = morph;

      const hidden = !isAppVisible();
      if (hidden) {
        smoothedEnergy *= 0.9;
        return;
      }

      const reduced = reduceMotionRef.current;

      if (!reduced) {
        const targetEnergy = energyFnRef.current ? energyFnRef.current() : 0;
        smoothedEnergy += (targetEnergy - smoothedEnergy) * 0.14;
        simTime += dt * (1 + smoothedEnergy * 0.65);
      } else {
        smoothedEnergy *= 0.9;
      }

      gl.useProgram(prog);
      gl.uniform1f(uTime, simTime);
      gl.uniform2f(uResolution, canvas.width, canvas.height);
      gl.uniform3fv(uColorsA, colorsARef.current);
      gl.uniform3fv(uColorsB, colorsBRef.current);
      gl.uniform1f(uMorph, morph);
      gl.uniform1f(uEnergy, smoothedEnergy);
      gl.uniform1f(uDarkMode, darkModeRef.current ? 1.0 : 0.0);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      rafId = requestAnimationFrame(render);
    };

    const unsubscribeVisibility = subscribeAppVisibility((visible) => {
      if (visible && !disposed && rafId === 0) {
        lastTs = performance.now();
        rafId = requestAnimationFrame(render);
      }
    });

    if (isAppVisible()) {
      rafId = requestAnimationFrame(render);
    }

    return () => {
      disposed = true;
      unsubscribeVisibility();
      if (rafId) cancelAnimationFrame(rafId);
      ro.disconnect();
      canvas.removeEventListener('webglcontextlost', handleContextLost);
      gl.deleteVertexArray(vao);
      gl.deleteProgram(prog);
      gl.deleteShader(vs);
      gl.deleteShader(fs);
    };
  }, []);

  if (fallbackMode) {
    const [c0, c1, c2, c3] = palette.swirlColors;
    return (
      <div
        className={`pointer-events-none select-none transition-all duration-1000 ${className}`}
        style={{
          opacity,
          background: darkMode
            ? `radial-gradient(circle at 22% 24%, ${c1}bb 0%, transparent 55%), radial-gradient(circle at 78% 30%, ${c2}aa 0%, transparent 58%), radial-gradient(circle at 46% 78%, ${c0}cc 0%, ${c3} 100%)`
            : `radial-gradient(circle at 24% 22%, ${c1}44 0%, transparent 58%), radial-gradient(circle at 78% 34%, ${c2}38 0%, transparent 60%), linear-gradient(180deg, #f8f8fa 0%, #efeff4 100%)`,
        }}
      />
    );
  }

  return (
    <canvas
      ref={canvasRef}
      aria-hidden="true"
      className={`pointer-events-none select-none w-full h-full block ${className}`}
      style={{ opacity }}
    />
  );
};

export default ArtworkSwirlCanvas;
