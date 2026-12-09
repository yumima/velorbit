extends SceneTree
## Captures the gear (R363) at the foot of the HUD as a ride shows it, in dark and light: a
## gear mid-range, a press flashing the hardest end, and ERG. For review images and the wiki.
## Run (software Vulkan on a virtual display):
## xvfb-run godot --path app --rendering-driver vulkan -s res://tests/gear_cassette_screenshots.gd

const STATES: Array[Dictionary] = [
	{"name": "mid", "number": 19, "presses": 0, "holds_power": false},
	{"name": "hardest", "number": 24, "presses": 1, "holds_power": false},
	{"name": "erg", "number": 12, "presses": 0, "holds_power": true},
]


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var out: String = OS.get_environment("SCREENSHOT_DIR")
	if out.is_empty():
		out = "user://screenshots"
	DirAccess.make_dir_recursive_absolute(out)
	root.size = Vector2i(340, 470)
	for light: bool in [false, true]:
		UiTheme.use_light(light)
		var stage: Control = Control.new()
		stage.theme = UiTheme.build()
		stage.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
		var backdrop: ColorRect = ColorRect.new()
		# A muted road-and-sky stand-in: the HUD floats over the world.
		backdrop.color = Color(0.36, 0.45, 0.4) if light else Color(0.16, 0.2, 0.19)
		backdrop.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
		stage.add_child(backdrop)
		var column: VBoxContainer = VBoxContainer.new()
		column.position = Vector2(24.0, 24.0)
		column.custom_minimum_size.x = 260.0
		column.add_theme_constant_override("separation", 8)
		stage.add_child(column)
		var metrics: PanelContainer = PanelContainer.new()
		var stack: VBoxContainer = VBoxContainer.new()
		stack.add_theme_constant_override("separation", 12)
		var hud: HudPanel = HudPanel.new()
		hud.show_layout(PackedStringArray(["power", "speed", "grade", "cadence"]))
		hud.show_samples()
		stack.add_child(hud)
		var cassette: GearCassette = GearCassette.new()
		stack.add_child(cassette)
		metrics.add_child(stack)
		column.add_child(metrics)
		root.add_child(stage)
		for state: Dictionary in STATES:
			var gear: Dictionary = {"number": state["number"], "of": 24, "ratio": 0.0}
			var presses: int = state["presses"]
			gear["limit_presses"] = 0
			gear["holds_power"] = state["holds_power"]
			cassette.show_gear(null)
			cassette.show_gear(gear)
			if presses > 0:
				gear["limit_presses"] = presses
				cassette.show_gear(gear)
			# Mid-flash for a limit, the pulse settled otherwise.
			await create_timer(0.15 if presses > 0 else 0.5).timeout
			await process_frame
			var path: String = out.path_join(
				"gear-cassette-%s-%s.png" % [state["name"], "light" if light else "dark"]
			)
			root.get_texture().get_image().save_png(path)
			print("saved ", path)
		stage.queue_free()
		await process_frame
	quit(0)
