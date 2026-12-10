extends SceneTree
## Quitting while background work is still queued ends the app instead of leaving it stuck
## (godotengine/godot#126038). The tasks stand in for the pipelines Godot compiles after drawing
## something new. A hang shows as this check running into its time limit.


func _initialize() -> void:
	root.add_child((load("res://scenes/main.tscn") as PackedScene).instantiate())
	_run.call_deferred()


func _run() -> void:
	await process_frame
	for i: int in range(4 * OS.get_processor_count()):
		WorkerThreadPool.add_task(OS.delay_msec.bind(20 + i))
	print("QUIT SMOKE TEST PASSED")
	quit(0)
