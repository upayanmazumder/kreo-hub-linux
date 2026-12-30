-- kreo-hub-linux rules for Hyprland 0.55 and later.
-- Hyprland 0.53 and 0.54 read hyprland.conf. Use kreo-hub.conf there.
--
-- Add this line to ~/.config/hypr/hyprland.lua:
--   dofile("/usr/share/kreo-hub-linux/contrib/hyprland/kreo-hub.lua")

-- Float the Kreo KB Hub window when kreo-hub show or kreo-hub open shows it.
hl.window_rule({
    name = "kreo-hub-float",
    match = { class = "^(oemdrv\\.exe)$" },
    float = true,
    center = true,
})

-- xembedsniproxy shows the XEmbed tray icon of the Hub as a small window.
-- Keep that window out of sight and out of focus.
-- The rule needs a proxy build that sets the xembedsniproxy window class.
-- Some builds set no class. The rule does not match on those builds.
hl.window_rule({
    name = "kreo-hub-hide-xembedsniproxy",
    match = { class = "^(xembedsniproxy)$" },
    workspace = "special:kreo-hub-xembed silent",
    no_initial_focus = true,
    no_focus = true,
})

-- kreo-hub.service starts with graphical-session.target.
-- uwsm starts that target. Without uwsm, start the service yourself:
-- hl.on("hyprland.start", function()
--     hl.exec_cmd("systemctl --user start kreo-hub.service")
-- end)
