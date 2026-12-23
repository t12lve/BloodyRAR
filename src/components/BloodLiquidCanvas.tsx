import { useEffect, useRef } from 'react';
import { AppSkin } from '../utils/archiveEngine';

interface BloodLiquidCanvasProps {
  skin: AppSkin;
  enabled?: boolean;
  height?: number;
  className?: string;
}

interface ViscousDrop {
  x: number;
  y: number;
  vy: number;
  r: number;
}

const SKIN_PALETTES: Record<
  AppSkin,
  { top: string; mid: string; deep: string; meniscus: string; highlight: string }
> = {
  dracula: {
    top: 'rgba(154, 20, 41, 0.72)',
    mid: 'rgba(84, 10, 23, 0.90)',
    deep: 'rgba(22, 4, 9, 0.98)',
    meniscus: 'rgba(235, 92, 114, 0.48)',
    highlight: 'rgba(255, 190, 200, 0.22)',
  },
  obsidian: {
    top: 'rgba(116, 26, 44, 0.56)',
    mid: 'rgba(48, 13, 22, 0.84)',
    deep: 'rgba(14, 12, 16, 0.98)',
    meniscus: 'rgba(214, 146, 158, 0.36)',
    highlight: 'rgba(240, 220, 225, 0.16)',
  },
  parchment: {
    top: 'rgba(146, 20, 38, 0.58)',
    mid: 'rgba(98, 12, 26, 0.80)',
    deep: 'rgba(54, 6, 15, 0.92)',
    meniscus: 'rgba(218, 86, 104, 0.45)',
    highlight: 'rgba(255, 225, 228, 0.28)',
  },
};

/**
 * Classy 2D viscous crimson lacquer pool simulation (coupled spring-damper wave equation).
 * Responds to pointer movement and clicks with damped harmonic ripples, pauses when hidden
 * or offscreen, and renders a calm static mirror surface under prefers-reduced-motion.
 */
export function BloodLiquidCanvas({
  skin,
  enabled = true,
  height = 128,
  className = '',
}: BloodLiquidCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const skinRef = useRef<AppSkin>(skin);
  const enabledRef = useRef<boolean>(enabled);
  const syncPlaybackRef = useRef<(() => void) | null>(null);

  skinRef.current = skin;
  enabledRef.current = enabled;

  useEffect(() => {
    syncPlaybackRef.current?.();
  }, [skin, enabled]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const prefersReduced =
      typeof window !== 'undefined' &&
      window.matchMedia &&
      window.matchMedia('(prefers-reduced-motion: reduce)').matches;

    const N = 84;
    const disp = new Float32Array(N);
    const vel = new Float32Array(N);
    const leftDeltas = new Float32Array(N);
    const rightDeltas = new Float32Array(N);
    const drops: ViscousDrop[] = [];

    // Seed gentle organic meniscus wave
    for (let i = 0; i < N; i++) {
      disp[i] = Math.sin((i / N) * Math.PI * 3.2) * 2.2;
    }

    let width = 0;
    let cssHeight = height;
    let rafId = 0;
    let isVisible = true;
    let frameCount = 0;

    const resize = () => {
      const rect = canvas.getBoundingClientRect();
      width = Math.max(1, rect.width);
      cssHeight = Math.max(1, rect.height || height);
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(cssHeight * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };

    const splash = (normX: number, strength: number) => {
      const idx = Math.max(2, Math.min(N - 3, Math.round(normX * (N - 1))));
      vel[idx] += strength;
      vel[idx - 1] += strength * 0.55;
      vel[idx + 1] += strength * 0.55;
    };

    const handlePointerMove = (e: PointerEvent) => {
      if (prefersReduced || !enabledRef.current) return;
      const rect = canvas.getBoundingClientRect();
      if (rect.width <= 0) return;
      const nx = (e.clientX - rect.left) / rect.width;
      splash(nx, 2.4);
    };

    const handlePointerDown = (e: PointerEvent) => {
      if (prefersReduced || !enabledRef.current) return;
      const rect = canvas.getBoundingClientRect();
      if (rect.width <= 0) return;
      const nx = (e.clientX - rect.left) / rect.width;
      splash(nx, 7.5);
    };

    canvas.addEventListener('pointermove', handlePointerMove, { passive: true });
    canvas.addEventListener('pointerdown', handlePointerDown, { passive: true });

    const drawFrame = (animate: boolean) => {
      const palette = SKIN_PALETTES[skinRef.current];
      const baseLine = cssHeight * 0.44;

      if (animate && !prefersReduced && enabledRef.current) {
        frameCount += 1;

        // Occasional single classy lacquer droplet forming and landing smoothly
        if (frameCount % 145 === 0 && drops.length < 2) {
          drops.push({
            x: 0.14 + Math.random() * 0.72,
            y: 4,
            vy: 0.35,
            r: 2.2 + Math.random() * 1.1,
          });
        }

        for (let i = drops.length - 1; i >= 0; i--) {
          const d = drops[i];
          d.vy += 0.11;
          d.y += d.vy;
          if (d.y >= baseLine) {
            splash(d.x, 4.8);
            drops.splice(i, 1);
          }
        }

        // Viscous crimson spring-damper integration
        const tension = 0.018;
        const damping = 0.042;
        const spread = 0.16;

        for (let i = 0; i < N; i++) {
          const ambient = Math.sin(frameCount * 0.018 + i * 0.14) * 0.025;
          const acc = -tension * disp[i] - damping * vel[i] + ambient;
          vel[i] += acc;
          disp[i] = Math.max(-16, Math.min(16, disp[i] + vel[i]));
        }

        for (let pass = 0; pass < 3; pass++) {
          for (let i = 0; i < N; i++) {
            if (i > 0) {
              leftDeltas[i] = spread * (disp[i] - disp[i - 1]);
              vel[i - 1] += leftDeltas[i];
            }
            if (i < N - 1) {
              rightDeltas[i] = spread * (disp[i] - disp[i + 1]);
              vel[i + 1] += rightDeltas[i];
            }
          }
          for (let i = 0; i < N; i++) {
            if (i > 0) disp[i - 1] += leftDeltas[i];
            if (i < N - 1) disp[i + 1] += rightDeltas[i];
          }
        }
      }

      ctx.clearRect(0, 0, width, cssHeight);

      // Draw falling viscous droplets with refined specular bead
      for (const d of drops) {
        const px = d.x * width;
        ctx.beginPath();
        ctx.ellipse(px, d.y, d.r * 0.82, d.r * 1.35, 0, 0, Math.PI * 2);
        ctx.fillStyle = palette.top;
        ctx.fill();
        ctx.beginPath();
        ctx.arc(px - d.r * 0.25, d.y - d.r * 0.35, d.r * 0.28, 0, Math.PI * 2);
        ctx.fillStyle = palette.highlight;
        ctx.fill();
      }

      // Main deep burgundy lacquer pool body
      const poolGrad = ctx.createLinearGradient(0, baseLine - 14, 0, cssHeight);
      poolGrad.addColorStop(0, palette.top);
      poolGrad.addColorStop(0.42, palette.mid);
      poolGrad.addColorStop(1, palette.deep);

      ctx.beginPath();
      ctx.moveTo(0, cssHeight);
      ctx.lineTo(0, baseLine + disp[0]);
      for (let i = 0; i < N - 1; i++) {
        const x0 = (i / (N - 1)) * width;
        const x1 = ((i + 1) / (N - 1)) * width;
        const cx = (x0 + x1) * 0.5;
        const cy = (baseLine + disp[i] + baseLine + disp[i + 1]) * 0.5;
        ctx.quadraticCurveTo(x0, baseLine + disp[i], cx, cy);
      }
      ctx.lineTo(width, baseLine + disp[N - 1]);
      ctx.lineTo(width, cssHeight);
      ctx.closePath();
      ctx.fillStyle = poolGrad;
      ctx.fill();

      // Specular meniscus highlight line along the liquid crest
      ctx.beginPath();
      ctx.moveTo(0, baseLine + disp[0]);
      for (let i = 0; i < N - 1; i++) {
        const x0 = (i / (N - 1)) * width;
        const x1 = ((i + 1) / (N - 1)) * width;
        const cx = (x0 + x1) * 0.5;
        const cy = (baseLine + disp[i] + baseLine + disp[i + 1]) * 0.5;
        ctx.quadraticCurveTo(x0, baseLine + disp[i], cx, cy);
      }
      ctx.lineTo(width, baseLine + disp[N - 1]);
      ctx.strokeStyle = palette.meniscus;
      ctx.lineWidth = 1.4;
      ctx.stroke();

      // Secondary subtle inner depth reflection ripple
      ctx.beginPath();
      const subOffset = 18;
      ctx.moveTo(0, baseLine + subOffset + disp[0] * 0.45);
      for (let i = 0; i < N - 1; i++) {
        const x0 = (i / (N - 1)) * width;
        const x1 = ((i + 1) / (N - 1)) * width;
        const cx = (x0 + x1) * 0.5;
        const cy = baseLine + subOffset + ((disp[i] + disp[i + 1]) * 0.5) * 0.45;
        ctx.quadraticCurveTo(x0, baseLine + subOffset + disp[i] * 0.45, cx, cy);
      }
      ctx.strokeStyle = palette.highlight;
      ctx.lineWidth = 1;
      ctx.stroke();
    };

    const stopLoop = () => {
      if (rafId !== 0) {
        window.cancelAnimationFrame(rafId);
        rafId = 0;
      }
    };

    const loop = () => {
      rafId = 0;
      if (!enabledRef.current || prefersReduced) {
        return;
      }
      if (isVisible && !document.hidden) {
        drawFrame(true);
      }
      rafId = window.requestAnimationFrame(loop);
    };

    const syncPlayback = () => {
      drawFrame(false);
      if (enabledRef.current && !prefersReduced && isVisible && !document.hidden) {
        if (rafId === 0) {
          rafId = window.requestAnimationFrame(loop);
        }
      } else {
        stopLoop();
      }
    };

    syncPlaybackRef.current = syncPlayback;

    const handleVisibilityChange = () => {
      syncPlayback();
    };

    resize();
    const ro = new ResizeObserver(() => {
      resize();
      drawFrame(false);
    });
    ro.observe(canvas);

    const io = new IntersectionObserver(
      (entries) => {
        isVisible = entries[0]?.isIntersecting ?? true;
        syncPlayback();
      },
      { threshold: 0.05 }
    );
    io.observe(canvas);
    document.addEventListener('visibilitychange', handleVisibilityChange);

    syncPlayback();

    return () => {
      syncPlaybackRef.current = null;
      stopLoop();
      ro.disconnect();
      io.disconnect();
      document.removeEventListener('visibilitychange', handleVisibilityChange);
      canvas.removeEventListener('pointermove', handlePointerMove);
      canvas.removeEventListener('pointerdown', handlePointerDown);
    };
  }, [height]);

  return (
    <canvas
      ref={canvasRef}
      aria-hidden="true"
      data-testid="blood-liquid-canvas"
      style={{ height: `${height}px` }}
      className={`block w-full select-none ${className}`}
    />
  );
}
