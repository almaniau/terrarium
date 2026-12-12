-- Exports one Aseprite source to what the game builds in. Run by
-- scripts/export-art.ps1:
--
--   aseprite -b --script-param src=<slug>.aseprite --script-param png=<slug>.png
--            --script-param ron=<slug>.ron --script scripts/art/export.lua
--
-- The sheet has one column per frame and one row per visible layer, bottom
-- layer first, each cell the sprite's size (a cel past the canvas edge is
-- clipped). The manifest names the frames by their tags (one tag per frame,
-- one frame per tag), gives the foot from the one-texel slice "foot", and
-- the FNV-1a hash of the source, so the game's tests notice a source edited
-- without exporting. Hidden layers are left out (use them for reference).

local function fail(msg)
  error("export-art: " .. msg, 0)
end

local src, png, ron = app.params["src"], app.params["png"], app.params["ron"]
if not (src and png and ron) then
  fail("needs --script-param src=..., png=..., and ron=...")
end

-- FNV-1a, 64 bits; Lua 5.4 integers wrap, like the game's u64.
local function fnv1a(path)
  local f = io.open(path, "rb") or fail("cannot read " .. path)
  local bytes = f:read("a")
  f:close()
  local h = 0xcbf29ce484222325
  for i = 1, #bytes do
    h = (h ~ bytes:byte(i)) * 0x100000001b3
  end
  return string.format("%016x", h)
end

local spr = Sprite { fromFile = src }
if spr.colorMode ~= ColorMode.RGB then
  fail(src .. ": use RGB color mode")
end
local w, h = spr.width, spr.height

local layers = {}
for _, l in ipairs(spr.layers) do
  if l.isVisible then
    if l.isGroup then
      fail(src .. ": layer \"" .. l.name .. "\" is a group; flatten it")
    end
    layers[#layers + 1] = l
  end
end
if #layers == 0 then
  fail(src .. ": no visible layer")
end

local names = {}
for _, t in ipairs(spr.tags) do
  local a, b = t.fromFrame.frameNumber, t.toFrame.frameNumber
  if a ~= b then
    fail(src .. ": tag \"" .. t.name .. "\" covers frames " .. a .. " to " .. b .. "; one frame each")
  end
  if names[a] then
    fail(src .. ": frame " .. a .. " has two tags, \"" .. names[a] .. "\" and \"" .. t.name .. "\"")
  end
  names[a] = t.name
end
for i = 1, #spr.frames do
  if not names[i] then
    fail(src .. ": frame " .. i .. " has no tag")
  end
end

local foot
for _, s in ipairs(spr.slices) do
  if s.name == "foot" then
    foot = s.bounds
  end
end
if not foot then
  fail(src .. ": no slice named \"foot\"")
end

local sheet = Image(w * #spr.frames, h * #layers, ColorMode.RGB)
for li, layer in ipairs(layers) do
  for fi = 1, #spr.frames do
    local cel = layer:cel(fi)
    if cel then
      local cell = Image(w, h, ColorMode.RGB)
      cell:drawImage(cel.image, cel.position, 255, BlendMode.SRC)
      sheet:drawImage(cell, Point((fi - 1) * w, (li - 1) * h), 255, BlendMode.SRC)
    end
  end
end
sheet:saveAs(png)

local out = io.open(ron, "wb") or fail("cannot write " .. ron)
out:write("// Exported from " .. app.fs.fileName(src) .. " by scripts/export-art.ps1; do not edit.\n")
out:write("(\n")
out:write("    source: \"" .. fnv1a(src) .. "\",\n")
out:write(string.format("    size: (%d, %d),\n", w, h))
out:write(string.format("    foot: (%d, %d),\n", foot.x, foot.y))
out:write("    layers: [")
for i, l in ipairs(layers) do
  out:write((i > 1 and ", " or "") .. string.format("%q", l.name))
end
out:write("],\n    frames: [\n")
for i = 1, #spr.frames do
  out:write("        " .. string.format("%q", names[i]) .. ",\n")
end
out:write("    ],\n)\n")
out:close()
print("export-art: wrote " .. png .. " and " .. ron .. " (" .. #spr.frames .. " frames, " .. #layers .. " layers)")
