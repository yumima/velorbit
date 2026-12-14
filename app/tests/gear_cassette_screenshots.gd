extends SceneTree
## Captures the gear (R363, R378) at the foot of the HUD as a ride shows it, in dark and light:
## the bike's chainrings and cassette with a gear mid-range, a press flashing the hardest end, a
## gear the trainer cannot brake as the road would, and ERG. For review images and the guides.
## Run (software Vulkan on a virtual display):
## xvfb-run godot --path app --rendering-driver vulkan -s res://tests/gear_cassette_screenshots.gd

## A 50/34 compact over an 11–34 twelve-speed cassette, as the default bike.
const CHAINRINGS: Array[int] = [34, 50]
const CASSETTE: Array[int] = [11, 12, 13, 14, 15, 17, 19, 21, 24, 27, 30, 34]
const STATES: Array[Dictionary] = [
	{"name": "mid", "number": 19, "ring": 1, "cog": 5, "presses": 0, "holds_power": false},
	{
		"name": "left-missing",
		"number": 19,
		"ring": 1,
		"cog": 5,
		"shifter": [0, 1],
		"holds_power": false,
	},
	{"name": "hardest", "number": 24, "ring": 1, "cog": 0, "presses": 1, "holds_power": false},
	{"name": "limited", "number": 23, "ring": 1, "cog": 1, "limited": true, "holds_power": false},
	{"name": "erg", "number": 12, "ring": 0, "cog": 3, "presses": 0, "holds_power": true},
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
			var gear: Dictionary = {
				"number": state["number"],
				"of": 24,
				"ratio": 0.0,
				"chainrings": PackedInt32Array(CHAINRINGS),
				"cassette": PackedInt32Array(CASSETTE),
				"chainring_index": state["ring"],
				"cog_index": state["cog"],
				"trainer_limited": state.get("limited", false),
				"limit_harder": true,
			}
			var sides: Array = state.get("shifter", [1, 1])
			gear["shifter"] = PackedByteArray(sides)
			var presses: int = state.get("presses", 0)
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
