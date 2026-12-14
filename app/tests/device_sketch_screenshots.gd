extends SceneTree
## Renders each device sketch with its batteries' levels told, to check how they read (R401).

const SHIFTERS: Array = [
	["zwift_ride", {"battery_left": 99, "battery_right": 42}],
	["zwift_click_v2", {"battery_left": 80, "battery_right": 15}],
	["zwift_click", {"battery": 85}],
]
const SENSORS: Array = [
	["heart_rate", {"battery": 85}],
	["power_meter", {"battery": 60}],
	["cadence", {"battery": 100}],
]


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var out: String = OS.get_environment("SCREENSHOT_DIR")
	if out.is_empty():
		out = "user://screenshots"
	DirAccess.make_dir_recursive_absolute(out)
	root.size = Vector2i(480, 360)
	var panel: PanelContainer = PanelContainer.new()
	panel.size = Vector2(480, 360)
	root.add_child(panel)
	for entry: Array in SHIFTERS + SENSORS:
		var sketch: DeviceSketch = DeviceSketch.new()
		sketch.custom_minimum_size = Vector2(460, 340)
		panel.add_child(sketch)
		var kind: String = entry[0]
		if entry in SHIFTERS:
			sketch.show_buttons(kind, [], 2)
		else:
			sketch.show_sensor(kind)
		var levels: Dictionary = entry[1]
		sketch.show_batteries(levels)
		await create_timer(0.3).timeout
		await process_frame
		var path: String = out.path_join("device-sketch-%s.png" % kind)
		root.get_texture().get_image().save_png(path)
		print("saved ", path)
		sketch.queue_free()
		await process_frame
	quit(0)
