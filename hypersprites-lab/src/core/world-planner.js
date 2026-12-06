import fs from 'node:fs';
import path from 'node:path';

/**
 * Concept Art & Worldbuilding Planning Engine for HyperSprites Lab.
 * Enforces industrial-design thinking: every character, structure, weapon, and map
 * must follow a coherent tech paradigm (-punk), power source, material economy,
 * functional mechanism, shape language, and locked color/rendering contract.
 */

export const TECH_PARADIGMS = {
  verdigris_solarpunk: {
    id: 'verdigris_solarpunk',
    name: 'Verdigris & Sun-Gold (Tidal Solarpunk)',
    powerSource: 'Captured ocean-tide kinetics channeled through inlaid solar-gold conduits and spinning bronze astrolabes.',
    dailyTechUse: 'Citizens harness sea-mist condensers, wind-sail cranes, and glowing tidal canals for clean energy and vertical coastal transit.',
    materials: ['carved volcanic basalt', 'oxidized verdigris copper', 'burnished solar-gold inlays', 'windswept terracotta sailcloth'],
    shapeLanguage: 'Sweeping asymmetrical crescents, tapered bronze arches, and stepped monolithic cliff terraces.',
    palette: {
      shadow: '#151C28',
      primary: '#2B7A78',
      accentWarm: '#E8993A',
      energy: '#5EF2E8',
    },
    renderingRule: 'Lineless sculpted oil-and-gouache digital brushwork, dramatic golden-hour key light with cool slate bounce light, razor-sharp metal speculars, soft atmospheric haze. Strictly NO black ink outlines, NO comic lineart, NO pixel art.',
  },
  steampunk: {
    id: 'steampunk',
    name: 'High-Pressure Steampunk (Brass & Boiler Baroque)',
    powerSource: 'Superheated coal-and-geothermal steam routed through riveted copper boilers, pressure gauges, and brass escapement gears.',
    dailyTechUse: 'Pneumatic courier tubes, articulated brass prosthetic tools, collapsible steam-valved weapons, and smog-filtered observatory towers.',
    materials: ['riveted aged brass', 'soot-darkened wrought iron', 'oiled mahogany timber', 'ribbed amber pressure-glass', 'heavy waxed leather'],
    shapeLanguage: 'Circular pressure domes, riveted pipe ribs, exposed interlocking gear silhouettes, and ornate Victorian iron filigree.',
    palette: {
      shadow: '#1C1614',
      primary: '#7A5438',
      accentWarm: '#D99B38',
      energy: '#FF7B29',
    },
    renderingRule: 'Rich lineless painterly concept art with warm furnace glow, cool fog-blue ambient shadows, brushed metallic speculars, and atmospheric steam plumes. Strictly NO black ink outlines, NO flat cartoon cel-shading, NO pixel art.',
  },
  arcanepunk_hextech: {
    id: 'arcanepunk_hextech',
    name: 'Arcanepunk / Hextech (Crystalline Art-Deco)',
    powerSource: 'Faceted arcane crystals suspended inside precision gilded brass gyroscopes that fold and unfold on demand.',
    dailyTechUse: 'Art-deco sky-lifts, collapsible runic gauntlets, crystalline streetlamps, and gilded bridge pylons powered by resonance cores.',
    materials: ['gilded filigree brass', 'white carved marble', 'deep cobalt enamel', 'faceted luminous arcane crystal', 'dark oiled leather'],
    shapeLanguage: 'Sharp Art-Deco sunburst geometry, concentric gold rings, and crystalline diamond facets.',
    palette: {
      shadow: '#121726',
      primary: '#244A75',
      accentWarm: '#E6B85C',
      energy: '#4CEBFF',
    },
    renderingRule: 'Riot Games / Arcane lineless painterly digital illustration: sculpted brush texture, vivid cyan rim-lighting, warm bounce light on skin and gold, cinematic depth. Strictly NO black ink outlines, NO pixel art.',
  },
  dieselpunk: {
    id: 'dieselpunk',
    name: 'Dieselpunk (Deco-Industrial Iron)',
    powerSource: 'Heavy combustion turbines, pressurized oil hydraulics, and glowing vacuum-tube relays.',
    dailyTechUse: 'Armored mono-rail dirigibles, hydraulic exo-frames, riveted steel bulkheads, and sodium-vapor floodlights.',
    materials: ['olive-drab painted steel', 'weathered cast iron', 'stained canvas', 'amber vacuum glass', 'grease-darkened chrome'],
    shapeLanguage: 'Heavy streamlined aerodynamic cowlings, bold rivets, chunky trapezoidal armor plates, and industrial exhaust stacks.',
    palette: {
      shadow: '#16181A',
      primary: '#4A554E',
      accentWarm: '#C9842B',
      energy: '#FFB833',
    },
    renderingRule: 'Gritty painterly concept-art brushwork with dramatic rim lighting, atmospheric oil-haze, and metallic edge wear. Strictly NO black ink outlines, NO pixel art.',
  },
  biopunk: {
    id: 'biopunk',
    name: 'Biopunk (Chitin & Bioluminescence)',
    powerSource: 'Symbiotic bioluminescent flora, living chitin exo-structures, and pressurized nectar-vein conduits.',
    dailyTechUse: 'Grown bone-and-resin architecture, living spore lanterns, tendril-hinged weapons, and pulsing greenhouse cathedrals.',
    materials: ['iridescent beetle chitin', 'translucent amber resin', 'bleached organic bone', 'velvety moss', 'glowing violet mycelium'],
    shapeLanguage: 'Organic ribcages, spiral nautilus shells, flowing tendril silhouettes, and asymmetrical cellular lattices.',
    palette: {
      shadow: '#12101D',
      primary: '#2A4D46',
      accentWarm: '#D96B43',
      energy: '#B066FF',
    },
    renderingRule: 'Lush painterly digital concept art with subsurface scattering on organic tissue, glowing rim light, and wet specular highlights. Strictly NO black ink outlines, NO pixel art.',
  },
};

/**
 * Create a complete, structured World Bible JSON that governs every asset in a game project.
 */
export function createWorldBible({
  worldName,
  paradigmId = 'verdigris_solarpunk',
  cultureSummary,
  architectureNotes,
  referenceImages = [],
} = {}) {
  const paradigm = TECH_PARADIGMS[paradigmId];
  if (!paradigm) throw new Error(`Unknown tech paradigm: ${paradigmId}. Options: ${Object.keys(TECH_PARADIGMS).join(', ')}`);

  return {
    version: '1.0',
    worldName: worldName || paradigm.name,
    paradigmId: paradigm.id,
    paradigmName: paradigm.name,
    worldRules: {
      powerSource: paradigm.powerSource,
      dailyTechUse: paradigm.dailyTechUse,
      cultureSummary: cultureSummary || `Society engineered around ${paradigm.name.toLowerCase()}, where every tool and structure reflects functional craft.`,
      architectureNotes: architectureNotes || `Built from ${paradigm.materials.join(', ')} using ${paradigm.shapeLanguage}`,
    },
    visualContract: {
      materials: paradigm.materials,
      shapeLanguage: paradigm.shapeLanguage,
      palette: paradigm.palette,
      renderingRule: paradigm.renderingRule,
    },
    referenceChain: referenceImages, // Exact file paths to master style/arena/hero references
    plannedAssets: [],
  };
}

/**
 * Validate and register a planned Concept Art Asset Brief into the World Bible.
 * Forces industrial-design clarity BEFORE any image generation happens!
 */
export function planAssetBrief(bible, brief) {
  const required = ['id', 'category', 'name', 'purpose', 'mechanism'];
  const missing = required.filter((k) => !brief[k] || !String(brief[k]).trim());
  if (missing.length) {
    throw new Error(`Incomplete Concept Art Brief — missing required planning fields: ${missing.join(', ')}`);
  }
  const validCategories = ['character', 'animation_sheet', 'structure', 'prop', 'environment', 'vfx', 'ui'];
  if (!validCategories.includes(brief.category)) {
    throw new Error(`Invalid category "${brief.category}". Expected one of: ${validCategories.join(', ')}`);
  }

  const entry = {
    id: brief.id,
    category: brief.category,
    name: brief.name,
    purpose: brief.purpose,         // Why does this exist in the world / gameplay?
    mechanism: brief.mechanism,     // Industrial design: how does it open, vent, articulate, or work?
    silhouetteCue: brief.silhouetteCue || bible.visualContract.shapeLanguage,
    cameraAngle: brief.cameraAngle || (brief.category === 'environment' ? 'isometric 2D game arena view' : 'clean 3/4 concept production view'),
    background: brief.background || (brief.category === 'environment' ? 'full atmospheric world background' : 'flat neutral warm-gray studio background for clean alpha slicing'),
  };

  const existingIdx = bible.plannedAssets.findIndex((a) => a.id === entry.id);
  if (existingIdx >= 0) bible.plannedAssets[existingIdx] = entry;
  else bible.plannedAssets.push(entry);

  return entry;
}

/**
 * Compile a locked World Bible + Asset Brief into a directed, non-generic Nano Banana prompt.
 */
export function compileDirectedPrompt(bible, assetBrief) {
  const vc = bible.visualContract;
  const wr = bible.worldRules;
  const pal = Object.entries(vc.palette).map(([k, v]) => `${k} ${v}`).join(', ');

  return [
    `WORLD & ART DIRECTION (${bible.worldName} — ${bible.paradigmName}):`,
    `Match the exact brushwork, lighting temperature, material rendering, and cohesion of the attached reference images.`,
    `ASSET TO DESIGN: ${assetBrief.name} (${assetBrief.category}, ${assetBrief.cameraAngle}).`,
    `IN-WORLD PURPOSE: ${assetBrief.purpose}.`,
    `INDUSTRIAL DESIGN & MECHANISM: ${assetBrief.mechanism}.`,
    `WORLD TECHNOLOGY CONTEXT: ${wr.powerSource}`,
    `MATERIALS & SHAPE LANGUAGE: Built from ${vc.materials.join(', ')}. Silhouette follows ${assetBrief.silhouetteCue}.`,
    `LOCKED COLOR SCRIPT: ${pal}.`,
    `RENDERING CONTRACT: ${vc.renderingRule}`,
    `FRAMING: ${assetBrief.background}. Zero text, zero labels, zero watermarks, zero UI overlays.`,
  ].join(' ');
}

export function saveWorldBible(bible, filePath) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  fs.writeFileSync(filePath, JSON.stringify(bible, null, 2));
}

export function loadWorldBible(filePath) {
  return JSON.parse(fs.readFileSync(filePath, 'utf8'));
}
