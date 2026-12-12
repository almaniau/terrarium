-- Builds an Aseprite source from a family's baked frames, as written by
-- `terrarium --export-bakes DIR FAMILY`. Run by scripts/import-art.ps1:
--
--   aseprite -b --script-param dir=DIR/<slug> --script-param out=<slug>.aseprite
--            --script scripts/art/import.lua
--
-- The sprite gets one layer per baked layer (bottom first), one frame per
-- baked frame, a one-frame tag per frame named by its label ("summer",
-- "winter site", "autumn full 2"), and a one-texel slice "foot" on the
-- texel the sprite stands on. Frames in an animation ("anim NAME FROM TO
-- MS..." in frames.txt) get one tag over them all and their durations
-- instead. scripts/art/export.lua reads those back.

local function fail(msg)
  error("import-art: " .. msg, 0)
end

local dir = app.params["dir"]
local out = app.params["out"]
if not dir or not out then
  fail("needs --script-param dir=... and --script-param out=...")
end

local list = io.open(app.fs.joinPath(dir, "frames.txt"), "r")
if not list then
  fail("no frames.txt in " .. dir)
end

local w, h, fx, fy
local layers, frames, anims = {}, {}, {}
for line in list:lines() do
  local key, rest = line:match("^(%S+)%s+(.*)$")
  if key == "size" then
    w, h = rest:match("^(%d+) (%d+)$")
    w, h = tonumber(w), tonumber(h)
  elseif key == "foot" then
    fx, fy = rest:match("^(%d+) (%d+)$")
    fx, fy = tonumber(fx), tonumber(fy)
  elseif key == "layers" then
    for name in rest:gmatch("%S+") do
      layers[#layers + 1] = name
    end
  elseif key == "anim" then
    local name, from, to, ms = rest:match("^(%S+) (%d+) (%d+) (.+)$")
    if not name then
      fail("frames.txt: cannot read \"" .. line .. "\"")
    end
    local a = { name = name, from = tonumber(from) + 1, to = tonumber(to) + 1, ms = {} }
    for d in ms:gmatch("%d+") do
      a.ms[#a.ms + 1] = tonumber(d)
    end
    if #a.ms ~= a.to - a.from + 1 then
      fail("frames.txt: \"" .. line .. "\" needs a duration per frame")
    end
    anims[#anims + 1] = a
  elseif key == "frame" then
    local nn, label = rest:match("^(%d+) (.+)$")
    frames[#frames + 1] = { nn = nn, label = label }
  elseif line ~= "" then
    fail("frames.txt: cannot read \"" .. line .. "\"")
  end
end
list:close()
if not (w and h and fx and fy) or #layers == 0 or #frames == 0 then
  fail("frames.txt needs size, foot, layers, and at least one frame")
end

local spr = Sprite(w, h, ColorMode.RGB)
local made = { spr.layers[1] }
made[1].name = layers[1]
for i = 2, #layers do
  local l = spr:newLayer()
  l.name = layers[i]
  made[i] = l
end
for i = 2, #frames do
  spr:newEmptyFrame()
end
for f, fr in ipairs(frames) do
  for i, name in ipairs(layers) do
    local path = app.fs.joinPath(dir, fr.nn .. "-" .. name .. ".png")
    if not app.fs.isFile(path) then
      fail("missing " .. path)
    end
    spr:newCel(made[i], f, Image { fromFile = path }, Point(0, 0))
  end
end
local animated = {}
for _, a in ipairs(anims) do
  local tag = spr:newTag(a.from, a.to)
  tag.name = a.name
  for f = a.from, a.to do
    animated[f] = true
    spr.frames[f].duration = a.ms[f - a.from + 1] / 1000
  end
end
for f, fr in ipairs(frames) do
  if not animated[f] then
    local tag = spr:newTag(f, f)
    tag.name = fr.label
  end
end
local foot = spr:newSlice(Rectangle(fx, fy, 1, 1))
foot.name = "foot"
spr:saveAs(out)
print("import-art: wrote " .. out .. " (" .. #frames .. " frames, " .. #layers .. " layers)")
