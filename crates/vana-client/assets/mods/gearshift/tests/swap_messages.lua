-- Gearshift's Swap Messages: off, a swap says nothing; on, each front end's line gives why and the pieces, the same
-- line is said once in a while, and a file's own swap output takes its place.

local sent, said = {}, {}
local ITEMS = {
  [1001] = { name = "Fast Hat", log_name = "Fast Hat", slots = 1 << 4, jobs = 1 << 3, level = 1 },
  [1002] = { name = "Cast Coat", log_name = "Cast Coat", slots = 1 << 5, jobs = 1 << 3, level = 1 },
  [1003] = { name = "Heal Gloves", log_name = "Healing Gloves", slots = 1 << 6, jobs = 1 << 3, level = 1 },
  [1004] = { name = "Idle Hat", log_name = "Idle Hat", slots = 1 << 4, jobs = 1 << 3, level = 1 },
}
local FILES = {}
game = {
  player = function() return { name = "Tester", id = 100, index = 1, main_job = 3, main_level = 75, sub_job = 4,
    sub_level = 37, hp = 900, mp = 500, tp = 0, hpp = 100, mpp = 100, hp_max = 900, mp_max = 500, status = 0, zone = 230 } end,
  equipment = function() return {} end,
  items = function(bag) if bag ~= 0 then return {} end
    return { { bag = 0, slot = 1, id = 1001, count = 1, locked = 0 }, { bag = 0, slot = 2, id = 1002, count = 1, locked = 0 },
      { bag = 0, slot = 3, id = 1003, count = 1, locked = 0 }, { bag = 0, slot = 4, id = 1004, count = 1, locked = 0 } } end,
  buffs = function() return {} end,
  target = function() return nil end,
  entity = function(id) return { id = id, index = 5, name = "Tester", kind = "player", me = true, hpp = 100, distance = 0, status = 0 } end,
  entity_by_tag = function() return nil end,
  time = function() return { weekday = 0, moon_phase = 0, moon = 50, hour = 12, minute = 0, day = 1 } end,
  weather = function() return 0 end,
  info = function() return { mog_house = false, zone = 230 } end,
  party = function() return {} end,
  find_items = function() return {} end,
  entities = function() return {} end,
}
res = setmetatable({
  item = function(id) return ITEMS[id] end,
  spell = function(id) if id == 1 then return { name = "Cure", kind = 1, skill = 33, element = 6, mp = 8, cast_time = 2, recast = 5, targets = 63 } end end,
  ability = function() return nil end,
  job = function(id) return ({ "WAR", "MNK", "WHM", "BLM" })[id] end,
  status = function() return nil end,
  zone = function() return "Somewhere" end,
  day = function() return "Firesday" end, moon = function() return "Full Moon" end, weather = function() return "Clear" end,
}, { __index = function() return function() return nil end end })
packets.inject_out = function(d) sent[#sent + 1] = d end
fs = { list = function(dir) local t = {} for k in pairs(FILES) do local n = k:match("^" .. dir:gsub("%p", "%%%0") .. "([^/]+)$") if n then t[#t + 1] = n end end return t end,
  read = function(p) return FILES[p] end, exists = function(p) return FILES[p] ~= nil end }
chat = { add = function(t) said[#said + 1] = t end }
local function cast_packet()
  return packets.build(0x01A, string.pack("<I4I2I2I4fff", 100, 1, 3, 1, 0, 0, 0))
end
local function ids()
  local t = {}
  for _, d in ipairs(sent) do t[#t + 1] = string.format("%03X", string.unpack("<I2", d) & 0x1ff) end
  return table.concat(t, " ")
end
local core = require("src.core")

FILES["gearswap/Tester_WHM.lua"] = [[
  function get_sets()
    sets.precast = { FC = { head = "Fast Hat", body = "Cast Coat" } }
    sets.midcast = { Cure = { hands = "Healing Gloves" } }
  end
  function precast(spell) if spell.action_type == "Magic" then equip(sets.precast.FC) end end
  function midcast(spell) if spell.english == "Cure" then equip(sets.midcast.Cure) end end
]]
local gs = require("src.gs")
local on, now = false, 0
core.H.swap_lines = function() return on end
core.H.now = function() return now end
-- The lines said while `f` runs, but for the files' own "loaded" ones.
local function lines(f)
  said, core.sent = {}, {}
  f()
  local t = {}
  for _, s in ipairs(said) do if not s:find("loaded", 1, true) then t[#t + 1] = s end end
  return table.concat(t, "\n")
end
local function expect(got, want) assert(got == want, "\n" .. got .. "\nnot\n" .. want) end
local function cure() return core.parse_action({ id = 0x01A, data = cast_packet() }) end

gs.load(gs.find())
local function gs_cure()
  gs.typed('/ma "Cure" <me>')
  gs.action(cure())
end
expect(lines(gs_cure), "")
on = true
local want = "Gearshift: precast, Cure: head Fast Hat, body Cast Coat.\nGearshift: midcast, Cure: hands Heal Gloves."
expect(lines(gs_cure), want)
gs.command({ "showswaps" })
expect(lines(gs_cure), "Gearshift: precast: head: Fast Hat, body: Cast Coat\nGearshift: midcast: hands: Heal Gloves")
gs.command({ "showswaps" })
gs.unload()

FILES["ashitacast/Tester_100/WHM.lua"] = [[
  local profile = {}
  profile.Sets = { Precast = { Head = "Fast Hat", Body = "Cast Coat" }, Cure = { Hands = "Heal Gloves" } }
  profile.HandlePrecast = function() gFunc.EquipSet("precast") end
  profile.HandleMidcast = function() if gData.GetAction().Name == "Cure" then gFunc.EquipSet(profile.Sets.Cure) end end
  return profile
]]
local lac = require("src.lac")
lac.load(lac.find())
expect(lines(function() lac.action(cure()) end),
  "Gearshift: HandlePrecast, Cure: head Fast Hat, body Cast Coat.\nGearshift: HandleMidcast, Cure: hands Heal Gloves.")
expect(lines(function() lac.command({ "equip", "head", "Idle Hat" }) end), "Gearshift: a command: head Idle Hat.")
lac.unload()

FILES["ashitacast/Tester_WHM.xml"] = [[<?xml version="1.0"?>
  <ashitacast>
    <sets>
      <set name="Base"><head>Idle Hat</head></set>
      <set name="FC" baseset="Base"><head>Fast Hat</head><body>Cast Coat</body></set>
    </sets>
    <precast><equip set="FC"/></precast>
    <midcast>
      <if ad_name="Cure*" p_mainjob="WHM"><equip><hands>Heal Gloves</hands></equip></if>
      <else><echo>not a cure</echo></else>
    </midcast>
  </ashitacast>]]
local ac = require("src.acxml")
ac.load(ac.find())
expect(lines(function() ac.action(cure()) end),
  "Gearshift: precast, Cure: head Fast Hat, body Cast Coat.\nGearshift: midcast, Cure: hands Heal Gloves.")

ac.unload()

FILES["spellcast/Tester/WHM.xml"] = [[<?xml version="1.0"?>
  <spellcast>
    <sets><group name="g" default="yes"><set name="FC"><head>Fast Hat</head></set></group></sets>
    <rules><equip when="precast" set="FC" /></rules>
  </spellcast>]]
timer = { after = function() end }
local sc = require("src.spellcast")
sc.load(sc.find())
expect(lines(function() sc.typed('/ma "Cure" <me>') end), "Gearshift: precast, Cure: head Fast Hat.")

-- The same line is said once in SAME_FOR seconds; a slot emptied is "off".
local function off() core.tell("why", { { slot = 11, bag = 0, index = 0 } }) end
expect(lines(function() off() off() end), "Gearshift: why: left ear off.")
now = 9.9
expect(lines(off), "")
now = 10
expect(lines(off), "Gearshift: why: left ear off.")
