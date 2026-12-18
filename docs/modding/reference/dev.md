# `dev`

**Fork only** (delphyne/vana-client; ours, not upstream's or retail's). `dev` reads the client's own drawing and
event state, the parts no [`game`](game.md) call shows: which motions an actor is posing and where an event's script
stands. It is for bug reports and debugging (mod-dev-utils' `/claude` puts both in its report). The fields follow
the client's structures and change with them: nothing here is a stable API. The calls only read, need no permission,
and work where [`game`](game.md) does.

| Function | Description |
| --- | --- |
| [`dev.actor(key)`](#devactor) | An actor's model and its queued motions. |
| [`dev.event()`](#devevent) | The running event's script threads, actor bodies and holds. |

The event [`dev_motion`](events.md#dev_motion) goes with them: an actor's queued motion changed.

## `dev.actor`

```lua
dev.actor(key) -> table?
```

The actor drawn for an entity: its model and the motions queued on it.

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `key` | `integer` | yes | A server id or an index, as [`game.entity`](game.md#gameentity). |

**Returns** `table?`: nil when the key names no actor (not in the zone, or not drawn yet). Otherwise:

| Field | Type | Description |
| --- | --- | --- |
| `id` | `integer` | The actor's server id. |
| `source` | `string` | The model's source as the client keys it (a look's race, face and equipment, an NPC model, a file). |
| `loaded`, `failed` | `boolean` | Its model is loaded; its model failed to load. |
| `appear`, `alpha` | `number` | The load fade (0..1) and the model colour's alpha (0..128). |
| `rgb` | `number[]` | The model colour (128 is 1.0). |
| `scale`, `event_scale` | `number`, `number?` | The model's scale, and a scale an event's script set. |
| `top` | `number` | The posed model's top above its feet. |
| `motion` | `string` | The motion queued last. |
| `status_motion`, `queued_status`, `queued_rate` | `string`, `string`, `number` | The status motion (idle, walk, run ...) last started, last queued, and its rate. |
| `motion_lock` | `boolean` | The status motion is not switched (a scheduler's hold). |
| `motion_link` | `integer?` | The actor whose motion frame this one's never runs ahead of. |
| `emote`, `mouth` | `string?`, `string` | The emote playing; the face motion a spoken line plays. |
| `weapon_drawn`, `cloth`, `pending_scheduler` | `boolean` | The weapon is out; the model has cloth; a scheduler waits for its files. |
| `anim_slot` | `integer` | The animation frame-rate slot (0..3). |
| `scheduler` | `table?` | The scheduler playing: `name`, `ticks` (into it), `length`. |
| `extra_files` | `integer[]` | Motion files stacked over the model (event banks, battle files). |
| `files`, `part_files` | `integer[]` | The model's files (with it loaded). |
| `skeleton`, `bones`, `parts`, `animations` | `string`, `integer` ... | The skeleton's name and bone count, mesh parts and the model's own animations. |
| `regions` | `table[]` | Every queued motion entry: `region` (0..6), `name`, `frame`, `frames`, `speed`, `rate`, `weight`, `blend`, `count` (0 loops, -1 finished), `state`. |

**Example**

```lua
local a = dev.actor(game.target().id)
for _, e in ipairs(a and a.regions or {}) do
  print(e.region, e.name, ("%.1f / %d"):format(e.frame, e.frames))
end
```

## `dev.event`

```lua
dev.event() -> table?
```

The event under way as its script runs it.

**Returns** `table?`: nil when no event runs. Otherwise:

| Field | Type | Description |
| --- | --- | --- |
| `id`, `zone`, `actor`, `mode` | `integer` | The start packet's event id, zone, actor (server id) and mode. |
| `params` | `integer[]` | Its eight parameters. |
| `threads` | `table[]` | Each VM's live threads: `actor`, `slot`, `prio`, `pc` and `op` (the opcode at `pc`). |
| `bodies` | `table[]` | Where the script holds each actor: `actor`, `pos` {x, y, z}, `dir`, `tilt`, `speed`, `anim_speed`, `no_ground`. |
| `bound`, `hidden` | `integer[]` | The actors bound to the event; those its script hides. |
| `idle` | `table` | Actor id -> the idle motion the script set. |
| `poses` | `table[]` | How the bound actors are drawn: `actor`, `pos`, `yaw`, `ratio`, `turning`. |

`actor` fields are server ids (our character's too).

**Example**

```lua
local ev = dev.event()
if ev then
  for _, t in ipairs(ev.threads) do print(("%x t%d pc %04x op %02x"):format(t.actor, t.slot, t.pc, t.op)) end
end
```
