-- Script MAME (0.287) : captures PNG à des numéros de trame précis (repris de PuceArcade CPS1).
--   S16_FRAMES = "120,600,1500" (1 = première trame émulée) ; S16_PREFIX = "f"
local frames, last = {}, 0
for n in string.gmatch(os.getenv("S16_FRAMES") or "120", "%d+") do
  local v = tonumber(n); frames[v] = true; if v > last then last = v end
end
local prefix = os.getenv("S16_PREFIX") or "f"
local count, screen = 0, nil
for _, s in pairs(manager.machine.screens) do screen = s; break end
-- Souscription dans une globale : sinon le ramasse-miettes Lua la supprime.
s16_snap_subscription = emu.add_machine_frame_notifier(function()
  count = count + 1
  if frames[count] then screen:snapshot(string.format("%s%06d.png", prefix, count)) end
  if count >= last then manager.machine:exit() end
end)
