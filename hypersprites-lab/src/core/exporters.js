import crypto from 'node:crypto';

/**
 * 1) Sprite Fusion canonical JSON format (compatible with bevy_spritefusion & @excaliburjs/plugin-spritefusion)
 */
export function exportSpriteFusionJSON(mapData) {
  return JSON.stringify({
    tileSize: mapData.tileSize,
    mapWidth: mapData.mapWidth,
    mapHeight: mapData.mapHeight,
    layers: mapData.layers.filter((l) => l.visible !== false).map((layer) => ({
      name: layer.name,
      collider: Boolean(layer.collider),
      tiles: layer.tiles.map((t) => {
        const entry = { id: String(t.id), x: t.x, y: t.y };
        if (t.attributes && Object.keys(t.attributes).length > 0) {
          entry.attributes = t.attributes;
        }
        return entry;
      }),
    })),
  }, null, 2);
}

/**
 * 2) Tiled JSON (.tmj) — works out-of-the-box with Phaser, GDevelop, Love2D, Excalibur
 */
export function exportTiledJSON(mapData, { tilesetImage = 'spritesheet.png', columns = 4, tileCount = 16 } = {}) {
  const { tileSize, mapWidth, mapHeight } = mapData;
  const visibleLayers = mapData.layers.filter((l) => l.visible !== false);

  const tiledLayers = visibleLayers.map((layer, idx) => {
    const data = new Array(mapWidth * mapHeight).fill(0);
    for (const t of layer.tiles) {
      if (t.x >= 0 && t.x < mapWidth && t.y >= 0 && t.y < mapHeight) {
        data[t.y * mapWidth + t.x] = Number(t.id) + 1; // Tiled GIDs are 1-based
      }
    }
    return {
      id: idx + 1,
      name: layer.name,
      type: 'tilelayer',
      visible: true,
      opacity: 1,
      x: 0,
      y: 0,
      width: mapWidth,
      height: mapHeight,
      properties: [{ name: 'collider', type: 'bool', value: Boolean(layer.collider) }],
      data,
    };
  });

  return JSON.stringify({
    compressionlevel: -1,
    height: mapHeight,
    infinite: false,
    layers: tiledLayers,
    nextlayerid: tiledLayers.length + 1,
    nextobjectid: 1,
    orientation: 'orthogonal',
    renderorder: 'right-down',
    tiledversion: '1.11.0',
    tileheight: tileSize,
    tilewidth: tileSize,
    type: 'map',
    version: '1.10',
    width: mapWidth,
    tilesets: [
      {
        columns,
        firstgid: 1,
        image: tilesetImage,
        imageheight: Math.ceil(tileCount / columns) * tileSize,
        imagewidth: columns * tileSize,
        margin: 0,
        name: 'tileset',
        spacing: 0,
        tilecount: tileCount,
        tileheight: tileSize,
        tilewidth: tileSize,
      },
    ],
  }, null, 2);
}

/**
 * 3) Tiled XML (.tmx) — works with Cocos, Godot importers, and raw Tiled
 */
export function exportTiledTMX(mapData, { tilesetImage = 'spritesheet.png', columns = 4, tileCount = 16 } = {}) {
  const { tileSize, mapWidth, mapHeight } = mapData;
  const visibleLayers = mapData.layers.filter((l) => l.visible !== false);
  const imgW = columns * tileSize;
  const imgH = Math.ceil(tileCount / columns) * tileSize;

  const layersXml = visibleLayers.map((layer, idx) => {
    const grid = new Array(mapWidth * mapHeight).fill(0);
    for (const t of layer.tiles) {
      if (t.x >= 0 && t.x < mapWidth && t.y >= 0 && t.y < mapHeight) {
        grid[t.y * mapWidth + t.x] = Number(t.id) + 1;
      }
    }
    const rows = [];
    for (let y = 0; y < mapHeight; y++) {
      rows.push(grid.slice(y * mapWidth, (y + 1) * mapWidth).join(','));
    }
    return [
      `  <layer id="${idx + 1}" name="${escapeXml(layer.name)}" width="${mapWidth}" height="${mapHeight}">`,
      `    <properties><property name="collider" type="bool" value="${Boolean(layer.collider)}"/></properties>`,
      `    <data encoding="csv">\n${rows.join(',\n')}\n    </data>`,
      `  </layer>`,
    ].join('\n');
  }).join('\n');

  return [
    `<?xml version="1.0" encoding="UTF-8"?>`,
    `<map version="1.10" tiledversion="1.11.0" orientation="orthogonal" renderorder="right-down" width="${mapWidth}" height="${mapHeight}" tilewidth="${tileSize}" tileheight="${tileSize}" infinite="0">`,
    `  <tileset firstgid="1" name="tileset" tilewidth="${tileSize}" tileheight="${tileSize}" tilecount="${tileCount}" columns="${columns}">`,
    `    <image source="${escapeXml(tilesetImage)}" width="${imgW}" height="${imgH}"/>`,
    `  </tileset>`,
    layersXml,
    `</map>`,
  ].join('\n');
}

/**
 * 4) Godot 4 TileSet (.tres) + TileMapLayer Scene (.tscn)
 */
export function exportGodot4(mapData, { tilesetImage = 'res://assets/spritesheet.png', columns = 4, tileCount = 16 } = {}) {
  const { tileSize } = mapData;
  const visibleLayers = mapData.layers.filter((l) => l.visible !== false);
  const hasCollider = visibleLayers.some((l) => l.collider);

  const tileDefs = [];
  for (let i = 0; i < tileCount; i++) {
    const cx = i % columns;
    const cy = Math.floor(i / columns);
    tileDefs.push(`${cx}:${cy}/0 = 0`);
    if (hasCollider) {
      const h = tileSize / 2;
      tileDefs.push(`${cx}:${cy}/0/physics_layer_0/polygon_0/points = PackedVector2Array(-${h}, -${h}, ${h}, -${h}, ${h}, ${h}, -${h}, ${h})`);
    }
  }

  const tilesetTres = [
    `[gd_resource type="TileSet" load_steps=3 format=3]`,
    ``,
    `[ext_resource type="Texture2D" path="${tilesetImage}" id="1_tex"]`,
    ``,
    `[sub_resource type="TileSetAtlasSource" id="TileSetAtlasSource_1"]`,
    `texture = ExtResource("1_tex")`,
    `texture_region_size = Vector2i(${tileSize}, ${tileSize})`,
    ...tileDefs,
    ``,
    `[resource]`,
    `tile_size = Vector2i(${tileSize}, ${tileSize})`,
    ...(hasCollider ? [`physics_layer_0/collision_layer = 1`] : []),
    `sources/0 = SubResource("TileSetAtlasSource_1")`,
  ].join('\n');

  const layerNodes = visibleLayers.map((layer) => {
    const coords = layer.tiles.map((t) => {
      const id = Number(t.id);
      const ax = id % columns;
      const ay = Math.floor(id / columns);
      // Packed cell format comment + standard Godot 4 set_cell data metadata
      return `Vector2i(${t.x}, ${t.y}): Vector2i(${ax}, ${ay})`;
    });
    return [
      `[node name="${layer.name.replace(/[^a-zA-Z0-9_]/g, '_')}" type="TileMapLayer" parent="."]`,
      `tile_set = ExtResource("1_ts")`,
      `metadata/collider = ${Boolean(layer.collider)}`,
      `metadata/tile_count = ${layer.tiles.length}`,
      `# Cells (${coords.length}): ${coords.slice(0, 6).join(', ')}${coords.length > 6 ? ', ...' : ''}`,
    ].join('\n');
  }).join('\n\n');

  const sceneTscn = [
    `[gd_scene load_steps=2 format=3]`,
    ``,
    `[ext_resource type="TileSet" path="res://assets/tileset.tres" id="1_ts"]`,
    ``,
    `[node name="Level" type="Node2D"]`,
    ``,
    layerNodes,
  ].join('\n');

  return { 'tileset.tres': tilesetTres, 'level.tscn': sceneTscn };
}

/**
 * 5) Godot 4 SpriteFrames (.tres) for AnimatedSprite2D from an AutoSprite-style atlas
 */
export function exportGodot4SpriteFrames(atlas, { texturePath = 'res://assets/spritesheet.png' } = {}) {
  const subResources = atlas.frames.map((f, i) => [
    `[sub_resource type="AtlasTexture" id="AtlasTexture_${i}"]`,
    `atlas = ExtResource("1_sheet")`,
    `region = Rect2(${f.x}, ${f.y}, ${f.w}, ${f.h})`,
  ].join('\n')).join('\n\n');

  const frameEntries = atlas.frames.map((_, i) => `{
"duration": 1.0,
"texture": SubResource("AtlasTexture_${i}")
}`).join(', ');

  return [
    `[gd_resource type="SpriteFrames" load_steps=${atlas.frames.length + 2} format=3]`,
    ``,
    `[ext_resource type="Texture2D" path="${texturePath}" id="1_sheet"]`,
    ``,
    subResources,
    ``,
    `[resource]`,
    `animations = [{`,
    `"frames": [${frameEntries}],`,
    `"loop": ${Boolean(atlas.loop)},`,
    `"name": &"${atlas.name}",`,
    `"speed": ${atlas.fps}.0`,
    `}]`,
  ].join('\n');
}

/**
 * 6) Unity TextureImporter .meta (sliced Multiple sprite sheet with deterministic GUID)
 */
export function exportUnitySpriteMeta(atlas, { pixelsPerUnit = 16 } = {}) {
  const guid = crypto.createHash('md5').update(`${atlas.name}:${atlas.frameWidth}x${atlas.frameHeight}`).digest('hex');
  const totalH = atlas.rows * atlas.frameHeight;

  const spritesYaml = atlas.frames.map((f) => {
    // Unity uses bottom-left Y origin
    const unityY = totalH - f.y - f.h;
    return [
      `      - name: ${f.name}`,
      `        rect:`,
      `          x: ${f.x}`,
      `          y: ${unityY}`,
      `          width: ${f.w}`,
      `          height: ${f.h}`,
      `        alignment: 7`,
      `        pivot: {x: 0.5, y: 0}`,
    ].join('\n');
  }).join('\n');

  return [
    `fileFormatVersion: 2`,
    `guid: ${guid}`,
    `TextureImporter:`,
    `  spriteMode: 2`,
    `  spritePixelsToUnits: ${pixelsPerUnit}`,
    `  filterMode: 0`,
    `  textureCompression: 0`,
    `  spriteSheet:`,
    `    sprites:`,
    spritesYaml,
  ].join('\n');
}

function escapeXml(str) {
  return String(str).replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}
