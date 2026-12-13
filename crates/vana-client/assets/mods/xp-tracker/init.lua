-- Experience, limit and capacity points with their rates per hour (the point-watch add-ons), in an edge window.
-- Experience comes from game.stats once a second: a level taken in counts the points that rolled over; a loss (a
-- death) counts nothing. Limit and capacity points come from the battle messages that give them, as PointWatch
-- counts them: the server sends their totals (s2c 0x063) when they are spent and at a zone, not with each gain, so
-- game.stats and game.job_points stand still in between. The window shows the last totals sent plus what the
-- messages gave since.

local LIMIT_PER_MERIT, CAPACITY_PER_JP = 10000, 30000
local MOST_JP = 500
-- The messages of a gain (param1 the points): limit points and their chain, capacity points and their chain.
local GAIN = { [371] = "limit", [372] = "limit", [718] = "capacity", [735] = "capacity" }
local PER = { limit = LIMIT_PER_MERIT, capacity = CAPACITY_PER_JP }

local last       -- the last reading
local gained     -- kind -> {total, since}
local held = {}  -- kind -> the totals the server last sent (sent_points, sent_banked) and ours since (points, banked)

local function reset()
  gained = { exp = { total = 0 }, limit = { total = 0 }, capacity = { total = 0 } }
end
reset()

local function commas(n)
  local s = tostring(math.floor(n))
  local out = s:reverse():gsub("(%d%d%d)", "%1,"):reverse()
  return (out:gsub("^,", ""))
end

local function rate(kind)
  local g = gained[kind]
  if not g.since then return nil end
  local hours = (os.time() - g.since) / 3600
  if hours < 1 / 60 then return nil end
  local r = g.total / hours
  if r >= 10000 then return ("%.1fk/h"):format(r / 1000) end
  return commas(r) .. "/h"
end

-- A kind's totals as the window shows them: the server's, taken anew whenever it sends other ones than last time
-- (`fresh`), else ours.
local function hold(kind, points, banked)
  local h = held[kind]
  if h and h.sent_points == points and h.sent_banked == banked then return h, false end
  h = { sent_points = points, sent_banked = banked, points = points, banked = banked }
  held[kind] = h
  return h, true
end

-- The totals sent for a kind: points, the merits or job points banked, and the most that can be.
local function sent(kind)
  local s, p = game.stats(), game.player()
  if kind == "limit" then
    if s and s.limit_points then return s.limit_points, s.merit_points, s.merit_max end
  elseif p and p.main_job then
    local jp = (game.job_points() or {})[p.main_job]
    if jp then return jp.capacity, jp.points, MOST_JP end
  end
end

local function reading()
  local s, p = game.stats(), game.player()
  if not s or not p or not p.main_job then return nil end
  local r = { job = p.main_job, level = p.main_level, exp = s.exp, exp_next = s.exp_next, merit_max = s.merit_max }
  local points, banked = sent("limit")
  if points then
    local h = hold("limit", points, banked)
    r.limit, r.merits = h.points, h.banked
  end
  points, banked = sent("capacity")
  if points then
    local h = hold("capacity", points, banked)
    r.capacity, r.jp = h.points, h.banked
  end
  return r
end

local function add(kind, n)
  if n <= 0 then return end
  local g = gained[kind]
  g.since = g.since or os.time()
  g.total = g.total + n
end

-- A gain's message: it counts, and goes on our totals unless the server's new ones came with it. Points past a
-- merit or job point bank it; with the most banked they stop one short, as the game holds them.
local function gain(kind, n)
  add(kind, n)
  local points, banked, most = sent(kind)
  if not points then return end
  local h, fresh = hold(kind, points, banked)
  if fresh then return end
  local per = PER[kind]
  h.points = h.points + n
  if h.points >= per and h.banked < (most or 0) then
    h.banked = math.min(h.banked + math.floor(h.points / per), most)
    h.points = h.points % per
  else
    h.points = math.min(h.points, per - 1)
  end
end

-- The experience that came in since the last reading.
local function count(a, b)
  if a.job ~= b.job then return end
  if b.level == a.level then
    add("exp", b.exp - a.exp)
  elseif b.level == a.level + 1 then
    add("exp", (a.exp_next - a.exp) + b.exp)
  end
end

local function rows(r)
  local out = {}
  local function row(label, value, of, kind)
    local per = rate(kind)
    out[#out + 1] = {
      type = "gauge", style = "row", label = per and (label .. "  " .. per) or label,
      text = commas(value) .. "/" .. commas(of), value = of > 0 and value / of or 0,
    }
  end
  if r.exp_next and r.exp_next > 0 then
    row("Experience", r.exp, r.exp_next, "exp")
  end
  if r.limit and r.level >= 75 then
    row(("Merits %d/%d"):format(r.merits, r.merit_max or 0), r.limit, LIMIT_PER_MERIT, "limit")
  end
  if r.capacity and r.level >= 99 then
    row(("Job Points %d"):format(r.jp), r.capacity, CAPACITY_PER_JP, "capacity")
  end
  return out
end

local function tick()
  local r = reading()
  if not r then return end
  if last then count(last, r) end
  last = r
  if not settings.get("on") then
    ui.close("xp")
    return
  end
  local els = rows(r)
  if #els == 0 then
    ui.close("xp")
    return
  end
  ui.window("xp", {
    edge = true, resize = true, width = 300, title = "XP",
    heading = ("%s %d"):format(res.job(r.job) or "", r.level or 0), elements = els,
  })
  ui.open("xp")
end

timer.every(1, tick)
events.on("job_change", function()
  last = nil
  held.capacity = nil
end)
events.on("battle_message", function(_, _, message, points)
  local kind = GAIN[message]
  if kind and points and points > 0 then gain(kind, points) end
end)
events.on("settings_changed", tick)

commands.register("xp", function(cmd)
  if (cmd or ""):lower() == "reset" then
    reset()
    chat.add("XP Tracker: the rates start again.")
  else
    chat.add("XP Tracker: //xp reset starts the rates again.")
  end
end)
