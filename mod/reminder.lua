-- In-game reminder to update the companion app.
--
-- The mod can't see which app version is installed, so the player confirms it:
-- the "Done" button stores the version in `storage` for that player, so the
-- confirmation belongs to the save (a script-written setting is not kept
-- across saves). That save stops reminding that player until a later mod
-- release ships a newer app.

local app = require("app_version")

local M = {}

local ENABLE_SETTING = "drp-app-update-reminder"
local FRAME = "drp_reminder_frame"
local BTN_DONE = "drp_reminder_done"
local BTN_CLOSE = "drp_reminder_close"

-- Players already evaluated since they joined or the save was loaded. Local on
-- purpose: it clears on every load, so the reminder comes back each session
-- until the player confirms.
local evaluated = {}

-- The version this player confirmed in this save ("0.0.0" if none).
local function acknowledged(player)
  storage.app_ack = storage.app_ack or {}
  return storage.app_ack[player.index] or "0.0.0"
end

-- "1.2.3" -> {1, 2, 3}. Anything unparseable counts as 0.
local function parse(version)
  local parts = {}
  for number in tostring(version):gmatch("%d+") do
    parts[#parts + 1] = tonumber(number)
  end
  return parts
end

-- True if version `a` is strictly lower than `b`, compared numerically.
function M.is_lower(a, b)
  local pa, pb = parse(a), parse(b)
  for i = 1, math.max(#pa, #pb, 3) do
    local x, y = pa[i] or 0, pb[i] or 0
    if x ~= y then
      return x < y
    end
  end
  return false
end

local function close_window(player)
  local frame = player.gui.screen[FRAME]
  if frame then
    frame.destroy()
  end
end

local function open_window(player)
  close_window(player)
  local frame = player.gui.screen.add({ type = "frame", name = FRAME, direction = "vertical" })

  local bar = frame.add({ type = "flow", direction = "horizontal" })
  bar.drag_target = frame
  bar.add({
    type = "label",
    caption = { "drp-reminder.title" },
    style = "frame_title",
    ignored_by_interaction = true,
  })
  local filler = bar.add({ type = "empty-widget", style = "draggable_space_header", ignored_by_interaction = true })
  filler.style.horizontally_stretchable = true
  filler.style.height = 24
  filler.style.right_margin = 4
  bar.add({
    type = "sprite-button",
    name = BTN_CLOSE,
    style = "frame_action_button",
    sprite = "utility/close",
    tooltip = { "drp-reminder.close-tooltip" },
  })

  local body = frame.add({ type = "flow", direction = "vertical" })
  body.style.maximal_width = 420
  local text = body.add({
    type = "label",
    caption = { "drp-reminder.message", app.COMPANION_APP_VERSION },
  })
  text.style.single_line = false
  body.add({ type = "label", caption = { "drp-reminder.link-hint" } })
  local box = body.add({ type = "textfield", text = app.URL })
  box.read_only = true
  box.style.horizontally_stretchable = true
  box.select_all()

  local off = body.add({ type = "label", caption = { "drp-reminder.turn-off" } })
  off.style.single_line = false
  off.style.top_margin = 4

  local buttons = frame.add({ type = "flow", direction = "horizontal" })
  buttons.style.top_margin = 8
  buttons.add({ type = "empty-widget" }).style.horizontally_stretchable = true
  buttons.add({
    type = "button",
    name = BTN_DONE,
    style = "confirm_button",
    caption = { "drp-reminder.done" },
  })

  frame.force_auto_center()
end

-- Decides whether `player` gets the reminder, and shows it. Safe to call
-- repeatedly: it acts at most once per join/load.
function M.check(player)
  if evaluated[player.index] or not player.connected then
    return
  end
  evaluated[player.index] = true

  local settings = player.mod_settings
  if not settings[ENABLE_SETTING].value then
    return
  end
  if not M.is_lower(acknowledged(player), app.COMPANION_APP_VERSION) then
    return
  end

  player.print({ "drp-reminder.chat", app.COMPANION_APP_VERSION })
  open_window(player)
end

function M.check_all()
  for _, player in pairs(game.connected_players) do
    M.check(player)
  end
end

function M.on_joined(player)
  evaluated[player.index] = nil
  M.check(player)
end

function M.on_left(player)
  evaluated[player.index] = nil
  close_window(player)
end

function M.on_gui_click(event)
  local name = event.element.name
  if name ~= BTN_DONE and name ~= BTN_CLOSE then
    return
  end
  local player = game.get_player(event.player_index)
  if name == BTN_DONE then
    storage.app_ack = storage.app_ack or {}
    storage.app_ack[player.index] = app.COMPANION_APP_VERSION
  end
  close_window(player)
end

return M
