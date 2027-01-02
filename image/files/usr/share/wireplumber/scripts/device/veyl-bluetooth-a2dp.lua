-- Veyl: a Bluetooth speaker appears before its music (A2DP) link is up, so the first
-- choice of profile finds only "off" or the audio gateway, neither of which plays sound,
-- and it is not made again. When the A2DP profiles arrive, switch to the best of them,
-- but only while the current profile has no output: a headset the user put in its call
-- profile stays there.
cutils = require ("common-utils")
log = Log.open_topic ("s-device")

local function profiles (device)
  local list, current = {}, nil
  for p in device:iterate_params ("EnumProfile") do
    local profile = cutils.parseParam (p, "EnumProfile")
    if profile then table.insert (list, profile) end
  end
  for p in device:iterate_params ("Profile") do
    current = cutils.parseParam (p, "Profile")
  end
  return list, current
end

SimpleEventHook {
  name = "device/veyl-bluetooth-a2dp",
  interests = {
    EventInterest {
      Constraint { "event.type", "=", "device-params-changed" },
      Constraint { "event.subject.param-id", "=", "EnumProfile" },
      Constraint { "device.api", "=", "bluez5" },
    },
  },
  execute = function (event)
    local device = event:get_subject ()
    local list, current = profiles (device)
    if current and current.name ~= "off" and current.name ~= "audio-gateway" then
      return
    end
    local best = nil
    for _, profile in ipairs (list) do
      if profile.available ~= "no" and (profile.name == "a2dp-sink" or profile.name == "a2dp-duplex") then
        if best == nil or profile.priority > best.priority then best = profile end
      end
    end
    if best == nil then return end
    log:info (device, "switching to " .. best.name .. " now that it is there")
    device:set_param ("Profile", Pod.Object {
      "Spa:Pod:Object:Param:Profile", "Profile",
      index = best.index,
      save = false,
    })
  end
}:register ()
