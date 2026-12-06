import fs from 'node:fs';

/**
 * HyperFrames-style Static Composition Linter for 2D Game Assets.
 * Enforces:
 *   1. Required metadata attributes (data-name, data-width, data-height, data-frames, data-fps)
 *   2. Deterministic seekable contract (window.__asset + seek())
 *   3. Zero non-deterministic calls (Date.now, performance.now, Math.random, fetch)
 */
export function lintCompositionSource(html, filename = 'composition.asset.html') {
  const errors = [];
  const warnings = [];

  const attr = (name) => {
    const m = html.match(new RegExp(`data-${name}\\s*=\\s*"([^"]+)"`));
    return m ? m[1] : null;
  };

  const meta = {
    name: attr('name'),
    width: Number(attr('width')),
    height: Number(attr('height')),
    frames: Number(attr('frames')),
    fps: Number(attr('fps')),
    loop: attr('loop') !== 'false',
  };

  if (!meta.name) errors.push('Missing required data-name="..." attribute');
  if (!Number.isInteger(meta.width) || meta.width < 8 || meta.width > 2048) {
    errors.push(`Invalid or missing data-width (got ${meta.width}, expected integer 8..2048)`);
  }
  if (!Number.isInteger(meta.height) || meta.height < 8 || meta.height > 2048) {
    errors.push(`Invalid or missing data-height (got ${meta.height}, expected integer 8..2048)`);
  }
  if (!Number.isInteger(meta.frames) || meta.frames < 1 || meta.frames > 256) {
    errors.push(`Invalid or missing data-frames (got ${meta.frames}, expected integer 1..256)`);
  }
  if (!Number.isInteger(meta.fps) || meta.fps < 1 || meta.fps > 60) {
    errors.push(`Invalid or missing data-fps (got ${meta.fps}, expected integer 1..60)`);
  }

  if (!/window\.__asset\s*=/.test(html)) {
    errors.push('Missing seekable contract: composition must assign window.__asset = { seek(frame, total) { ... } }');
  }
  if (!/\bseek\s*(\(|:)/.test(html)) {
    errors.push('Missing seek(frame, total) method on window.__asset');
  }
  if (!/<(canvas|svg)\b[^>]*id="stage"/.test(html)) {
    errors.push('Missing render target: <canvas id="stage"> or <svg id="stage">');
  }

  // Determinism rules (directly inspired by HyperFrames CLAUDE.md)
  const forbidden = [
    { re: /\bDate\.now\s*\(/, msg: 'Non-deterministic Date.now() is forbidden in compositions' },
    { re: /\bperformance\.now\s*\(/, msg: 'Non-deterministic performance.now() is forbidden in compositions' },
    { re: /\bMath\.random\s*\(/, msg: 'Unseeded Math.random() is forbidden; use a deterministic hash(frame, i)' },
    { re: /\bfetch\s*\(/, msg: 'Render-time network fetch() is forbidden in deterministic compositions' },
  ];
  for (const rule of forbidden) {
    if (rule.re.test(html)) errors.push(rule.msg);
  }

  if (/\brequestAnimationFrame\s*\(/.test(html)) {
    warnings.push('Avoid mutating state inside requestAnimationFrame(); drive animation purely from seek(frame, total)');
  }

  return { filename, ok: errors.length === 0, meta, errors, warnings };
}

export function lintCompositionFile(filePath) {
  const html = fs.readFileSync(filePath, 'utf8');
  return lintCompositionSource(html, filePath);
}
