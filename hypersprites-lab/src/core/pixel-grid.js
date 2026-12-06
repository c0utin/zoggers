import { encodePNG } from './png.js';

export function hexToRgba(hex) {
  if (!hex || hex === 'transparent' || hex === 'none') return [0, 0, 0, 0];
  const clean = hex.replace(/^#/, '').trim();
  if (clean.length === 3) {
    const r = parseInt(clean[0] + clean[0], 16);
    const g = parseInt(clean[1] + clean[1], 16);
    const b = parseInt(clean[2] + clean[2], 16);
    return [r, g, b, 255];
  }
  if (clean.length === 6) {
    return [
      parseInt(clean.slice(0, 2), 16),
      parseInt(clean.slice(2, 4), 16),
      parseInt(clean.slice(4, 6), 16),
      255,
    ];
  }
  if (clean.length === 8) {
    const a = parseInt(clean.slice(6, 8), 16);
    return [
      parseInt(clean.slice(0, 2), 16),
      parseInt(clean.slice(2, 4), 16),
      parseInt(clean.slice(4, 6), 16),
      a < 128 ? 0 : 255, // Binary transparency enforcement (SpriteForge spec)
    ];
  }
  throw new Error(`Invalid hex color: ${hex}`);
}

export function rgbaToHex(r, g, b, a = 255) {
  if (a < 128) return null;
  const h = (n) => Math.max(0, Math.min(255, Math.round(n))).toString(16).padStart(2, '0');
  return `#${h(r)}${h(g)}${h(b)}`;
}

// Perceptually weighted RGB distance (redmean approximation)
export function colorDistSq(c1, c2) {
  const rMean = (c1[0] + c2[0]) / 2;
  const dr = c1[0] - c2[0];
  const dg = c1[1] - c2[1];
  const db = c1[2] - c2[2];
  return (2 + rMean / 256) * dr * dr + 4 * dg * dg + (2 + (255 - rMean) / 256) * db * db;
}

export function snapColorToPalette(rgba, paletteRgba) {
  if (rgba[3] < 128) return [0, 0, 0, 0];
  let best = paletteRgba[0];
  let bestDist = Infinity;
  for (const p of paletteRgba) {
    const d = colorDistSq(rgba, p);
    if (d < bestDist) {
      bestDist = d;
      best = p;
    }
  }
  return [best[0], best[1], best[2], 255];
}

/**
 * Compile a SpriteForge-style palette + character grid into exact 1x RGBA + PNG.
 * Optionally locks every color to a strict projectPalette array of hex strings.
 */
export function compilePixelGrid(spec, { projectPalette = null } = {}) {
  const { palette, grid } = spec;
  if (!Array.isArray(grid) || grid.length === 0) {
    throw new Error('grid must be a non-empty array of strings');
  }
  const height = grid.length;
  const width = grid[0].length;
  if (width < 4 || width > 128 || height < 4 || height > 128) {
    throw new Error(`Grid dimensions ${width}x${height} out of bounds (4..128)`);
  }

  const lockedRgba = projectPalette && projectPalette.length
    ? projectPalette.map(hexToRgba).filter((c) => c[3] >= 128)
    : null;

  const resolvedPalette = {};
  for (const [key, val] of Object.entries(palette || {})) {
    let rgba = val ? hexToRgba(val) : [0, 0, 0, 0];
    if (lockedRgba && rgba[3] >= 128) {
      rgba = snapColorToPalette(rgba, lockedRgba);
    }
    resolvedPalette[key] = rgba;
  }
  if (!resolvedPalette['.']) resolvedPalette['.'] = [0, 0, 0, 0];

  const rgba = new Uint8Array(width * height * 4);
  const usedColors = new Set();

  for (let y = 0; y < height; y++) {
    const row = grid[y];
    if (row.length !== width) {
      throw new Error(`Row ${y} has length ${row.length}, expected ${width}`);
    }
    for (let x = 0; x < width; x++) {
      const ch = row[x];
      const color = resolvedPalette[ch] ?? [0, 0, 0, 0];
      const idx = (y * width + x) * 4;
      rgba[idx] = color[0];
      rgba[idx + 1] = color[1];
      rgba[idx + 2] = color[2];
      rgba[idx + 3] = color[3];
      if (color[3] >= 128) usedColors.add(rgbaToHex(...color));
    }
  }

  return {
    width,
    height,
    rgba,
    png: encodePNG(width, height, rgba),
    usedPalette: [...usedColors],
    spec: { width, height, palette, grid },
  };
}

/**
 * Build the structured system/user prompt for LLM-native pixel art generation (zero diffusion).
 */
export function buildLLMPixelPrompt({ prompt, width = 16, height = 16, palette = null, style = '16-bit SNES RPG' }) {
  const paletteLine = palette?.length
    ? `You MUST use ONLY these hex colors: ${palette.join(', ')}.`
    : 'Choose a cohesive, high-contrast 6-to-12 color pixel-art palette with dark outlines, midtones, and specular highlights.';

  return [
    `Create a crisp ${width}x${height} pixel-art sprite for: "${prompt}".`,
    `Style: ${style}.`,
    paletteLine,
    'Rules:',
    '- Output ONLY valid JSON with keys "palette" and "grid".',
    '- "palette" maps single ASCII characters to 6-digit hex strings (use "." mapped to null for transparent pixels).',
    `- "grid" is an array of exactly ${height} strings, each of length ${width}.`,
    '- Use selective dark outlines (hue-shifted darker shades, not pure black everywhere), clear silhouette, and light source from top-left.',
    '- No anti-aliasing blur, no stray single-pixel noise.',
  ].join('\n');
}

/**
 * Optional live LLM provider call (supports Anthropic, OpenAI, or Gemini via env vars).
 * Falls back cleanly to built-in high-craft procedural sprite presets when no API key is configured.
 */
export async function generateSpriteWithLLM({ prompt, width = 16, height = 16, palette = null, provider = 'auto' }) {
  const fullPrompt = buildLLMPixelPrompt({ prompt, width, height, palette });

  const useAnthropic = (provider === 'anthropic' || provider === 'auto') && process.env.ANTHROPIC_API_KEY;
  const useOpenAI = !useAnthropic && (provider === 'openai' || provider === 'auto') && process.env.OPENAI_API_KEY;
  const useGemini = !useAnthropic && !useOpenAI && (provider === 'gemini' || provider === 'auto') && process.env.GEMINI_API_KEY;

  if (useAnthropic) {
    const res = await fetch('https://api.anthropic.com/v1/messages', {
      method: 'POST',
      headers: {
        'content-type': 'application/json',
        'x-api-key': process.env.ANTHROPIC_API_KEY,
        'anthropic-version': '2023-06-01',
      },
      body: JSON.stringify({
        model: process.env.ANTHROPIC_MODEL || 'claude-sonnet-4-5',
        max_tokens: 4096,
        messages: [{ role: 'user', content: fullPrompt }],
      }),
    });
    if (!res.ok) throw new Error(`Anthropic API error: ${res.status}`);
    const data = await res.json();
    const text = data.content?.[0]?.text || '';
    const jsonMatch = text.match(/\{[\s\S]*\}/);
    if (!jsonMatch) throw new Error('Model did not return JSON pixel grid');
    return compilePixelGrid(JSON.parse(jsonMatch[0]), { projectPalette: palette });
  }

  if (useOpenAI) {
    const res = await fetch('https://api.openai.com/v1/chat/completions', {
      method: 'POST',
      headers: {
        'content-type': 'application/json',
        authorization: `Bearer ${process.env.OPENAI_API_KEY}`,
      },
      body: JSON.stringify({
        model: process.env.OPENAI_MODEL || 'gpt-4o',
        response_format: { type: 'json_object' },
        messages: [{ role: 'user', content: fullPrompt }],
      }),
    });
    if (!res.ok) throw new Error(`OpenAI API error: ${res.status}`);
    const data = await res.json();
    return compilePixelGrid(JSON.parse(data.choices[0].message.content), { projectPalette: palette });
  }

  if (useGemini) {
    const model = process.env.GEMINI_MODEL || 'gemini-2.5-pro';
    const res = await fetch(
      `https://generativelanguage.googleapis.com/v1beta/models/${model}:generateContent?key=${process.env.GEMINI_API_KEY}`,
      {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          contents: [{ parts: [{ text: fullPrompt }] }],
          generationConfig: { responseMimeType: 'application/json' },
        }),
      }
    );
    if (!res.ok) throw new Error(`Gemini API error: ${res.status}`);
    const data = await res.json();
    const text = data.candidates?.[0]?.content?.parts?.[0]?.text || '';
    return compilePixelGrid(JSON.parse(text), { projectPalette: palette });
  }

  // Deterministic high-craft built-in sprite presets for offline/zero-key testing
  const preset = pickPresetSprite(prompt);
  return compilePixelGrid(preset, { projectPalette: palette });
}

export const PRESET_SLIME_FRAMES = [
  // Frame 0: Idle rest
  {
    palette: {
      '.': null,
      'o': '#16302b',
      'd': '#256b46',
      'm': '#43b358',
      'l': '#8ae870',
      'h': '#e3ffba',
      'e': '#12171f',
      'w': '#ffffff',
      's': '#102420',
    },
    grid: [
      '................',
      '................',
      '................',
      '................',
      '.....oooooo.....',
      '...oommmmmmoo...',
      '..omllmmmmmmdo..',
      '..omhlmmmmmmmo..',
      '.omlmmmmmmmmmmo.',
      '.ommmemmmmemmdo.',
      '.ommmwmmmmwmmdo.',
      '.ommmmmmmmmmdoo.',
      '.odddddddddmdo..',
      '..oodddddddoo...',
      '...ossssssso....',
      '................',
    ],
  },
  // Frame 1: Squash anticipation
  {
    palette: {
      '.': null,
      'o': '#16302b',
      'd': '#256b46',
      'm': '#43b358',
      'l': '#8ae870',
      'h': '#e3ffba',
      'e': '#12171f',
      'w': '#ffffff',
      's': '#102420',
    },
    grid: [
      '................',
      '................',
      '................',
      '................',
      '................',
      '................',
      '....oooooooo....',
      '..oommmmmmmmoo..',
      '.omllmmmmmmmmmo.',
      '.omhlmmmmmmmmdo.',
      'omlmmemmmmemmmdo',
      'ommmmwmmmmwmmmdo',
      'oddddddddddddddo',
      '.oooddddddddooo.',
      '..oossssssssoo..',
      '................',
    ],
  },
  // Frame 2: Mid-air stretch jump
  {
    palette: {
      '.': null,
      'o': '#16302b',
      'd': '#256b46',
      'm': '#43b358',
      'l': '#8ae870',
      'h': '#e3ffba',
      'e': '#12171f',
      'w': '#ffffff',
      's': '#102420',
    },
    grid: [
      '................',
      '.....oooooo.....',
      '....ommmmmmo....',
      '...omllmmmmmo...',
      '...omhlmmmmmo...',
      '..omlmmmmmmmmo..',
      '..ommemmmmemmo..',
      '..ommwmmmmwmmo..',
      '..ommmmmmmmmmo..',
      '..ommmmmmmmmdo..',
      '...ommmmmmmdo...',
      '...oddddddddo...',
      '....oooooooo....',
      '................',
      '.....osssso.....',
      '................',
    ],
  },
  // Frame 3: Landing recovery
  {
    palette: {
      '.': null,
      'o': '#16302b',
      'd': '#256b46',
      'm': '#43b358',
      'l': '#8ae870',
      'h': '#e3ffba',
      'e': '#12171f',
      'w': '#ffffff',
      's': '#102420',
    },
    grid: [
      '................',
      '................',
      '................',
      '................',
      '................',
      '....oooooooo....',
      '..oommmmmmmmoo..',
      '.omllmmmmmmmmdo.',
      '.omhlmmmmmmmmdo.',
      '.omlmmemmmmemdo.',
      '.ommmmwmmmmwmdo.',
      '.ommmmmmmmmmdoo.',
      '.odddddddddmdo..',
      '..oodddddddoo...',
      '...ossssssso....',
      '................',
    ],
  },
];

export const PRESET_KNIGHT = {
  palette: {
    '.': null,
    'o': '#181825',
    'r': '#d64045',
    'R': '#8c2330',
    's': '#cdd6f4',
    'g': '#9399b2',
    'd': '#585b70',
    'y': '#f9e2af',
    'b': '#7c4d2b',
  },
  grid: [
    '......oooo......',
    '.....orrrro.....',
    '....oRrrrro.....',
    '....oooooo......',
    '...osssssso.....',
    '...osooosso.....',
    '...osggggso.....',
    '....oooooo......',
    '..oossssssoo..o.',
    '.osgssssssgsoyo.',
    '.osgssssssgsoyo.',
    '..oooggggooo.bo.',
    '....ogddgo...o..',
    '....og..go......',
    '...ood..doo.....',
    '...oo....oo.....',
  ],
};

export const PRESET_POTION = {
  palette: {
    '.': null,
    'o': '#1b1426',
    'c': '#a36a3e',
    'g': '#cbd8e6',
    'w': '#ffffff',
    'r': '#e63946',
    'l': '#ff758f',
    'd': '#9d174d',
  },
  grid: [
    '................',
    '......oooo......',
    '.....occcco.....',
    '.....oggggo.....',
    '......oggo......',
    '.....oggggo.....',
    '....oggggggo....',
    '...ogwllllggo...',
    '..ogwllrrrrrgo..',
    '..ogwrrrrrrrgo..',
    '..ogrrrrrrrrdo..',
    '..ogrrrrrrrddo..',
    '...oddddddddo...',
    '....oooooooo....',
    '................',
    '................',
  ],
};

function pickPresetSprite(prompt = '') {
  const p = prompt.toLowerCase();
  if (p.includes('knight') || p.includes('hero') || p.includes('warrior')) return PRESET_KNIGHT;
  if (p.includes('potion') || p.includes('bottle') || p.includes('flask')) return PRESET_POTION;
  return PRESET_SLIME_FRAMES[0];
}
