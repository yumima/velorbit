extends SceneTree
## Renders the Profile tab and the page that copies a rider between devices (R423), with a
## made-up device, for the guides. In the container, with throwaway XDG_DATA_HOME and
## XDG_CACHE_HOME: SCREENSHOT_DIR=… VELORBIT_RENDER_SOFTWARE=1 xvfb-run -a -s
## "-screen 0 1600x900x24" godot --path app --rendering-driver vulkan --audio-driver Dummy
## --resolution 1600x900 -s res://tests/copy_rider_screenshots.gd

const OTHER: String = "Rider · Linux"


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var main: Control = (load("res://scenes/main.tscn") as PackedScene).instantiate()
	root.add_child(main)
	await create_timer(1.0).timeout
	var start: StartPage = main.get_node("StartPage")
	var tabs: TabContainer = start.get("_tabs")
	tabs.current_tab = StartPage.Tab.PROFILE
	await create_timer(0.5).timeout
	for found: Node in start.find_children("*", "Button", true, false):
		var button: Button = found
		if button.is_visible_in_tree() and button.tooltip_text == tr("All settings"):
			button.pressed.emit()
			break
	await _save("profile")
	var dialog: CopyRiderDialog = start.find_children("*", "CopyRiderDialog", true, false)[0]
	dialog.open()
	await _save("copy-search")
	# The page as the views below say, not as the network does.
	dialog.set_process(false)
	for locale: String in ["en", "de"]:
		TranslationServer.set_locale(locale)
		dialog.show_view({"stage": "comparing", "code": 482913, "other": OTHER})
		await _save("copy-digits-" + locale)
		dialog.show_view({"stage": "paired", "other": OTHER, "rider": "Rider", "received": 1})
		dialog._add_target("Rider", "rider", true)
		dialog.list_changes(_changes(), false)
		await _save("copy-rider-" + locale)
		dialog.show_view({"stage": "searching"})
	quit()


func _save(shot: String) -> void:
	await create_timer(0.5).timeout
	var file: String = OS.get_environment("SCREENSHOT_DIR").path_join(shot + ".png")
	root.get_texture().get_image().save_png(file)
	print("saved ", shot)


func _changes() -> Array:
	return [
		{
			"part": "rider",
			"kind": "rider",
			"differences":
			[
				{"field": "weight", "mass": true, "here": 75.0, "there": 72.5},
				{"field": "ftp", "here": 200.0, "there": 245.0},
				{"field": "power_zones"},
			],
		},
		{
			"part": "preferences",
			"kind": "preferences",
			"differences": [{"field": "map_style"}, {"field": "voice"}],
		},
		{"part": "bike:0", "kind": "bike", "name": "Road bike", "new": true},
		{
			"part": "bike:1",
			"kind": "bike",
			"name": "Gravel bike",
			"differences":
			[{"field": "weight", "mass": true, "here": 9.5, "there": 8.9}, {"field": "gears"}],
		},
		{"part": "hud", "kind": "hud"},
	]
