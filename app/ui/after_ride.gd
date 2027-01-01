class_name AfterRide
extends RefCounted
## What Done on a finished ride does (R42, R60, R427), from its quick summary or its details: the
## ride goes up to the accounts that upload by themselves, its pictures go to the Downloads folder
## and are to be added on Strava once the ride is there (R432), and a rider without a Strava
## account gets to Strava's own upload page.


## Keeps the ride `upload` is for, with its `pictures` and `strava` as ticked, and returns once
## the rider is done with Strava's page. False if the ride could not be saved for that page,
## which `upload` tells: nothing has been sent anywhere then.
static func done(orqwa: OrqwaApp, upload: UploadMenu, pictures: bool, strava: bool) -> bool:
	var ride: Dictionary = upload.ride()
	var guided: bool = strava and upload.needs_guide()
	if guided and not upload.guide(pictures):
		return false
	var adds: bool = strava and upload.uploads_to_strava()
	if adds:
		var path: String = ride["path"]
		var title: String = ride["title"]
		StravaPictures.expect(orqwa, path, title)
	keep(orqwa, ride, pictures and not guided)
	if guided:
		await upload.guide_closed
	return true


## Keeps `ride` (as `UploadMenu.ride()` gives it) without asking or showing anything.
static func keep(orqwa: OrqwaApp, ride: Dictionary, pictures: bool) -> void:
	var path: String = ride["path"]
	# The rider's own name, or none: the core names it after its route (R356).
	var own_name: String = ride["name"]
	orqwa.keep_ride(path, own_name)
	if pictures:
		var title: String = ride["title"]
		orqwa.export_ride_pictures(path, StravaUploadDialog.downloads_folder(), title)
