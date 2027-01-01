# Uploading rides

Connect **intervals.icu** or **Strava** to upload rides manually or automatically.
On **Profile**, expand your rider's card and find **Accounts**.

## Connecting intervals.icu

1. On intervals.icu, open **Settings → Developer Settings** and copy your **API key**.
   Create one if needed.
2. In velo^orbit, press **Connect…** beside intervals.icu and paste the key.

![Connecting intervals.icu](../images/app/account-dialog.png)

## Connecting Strava

You need your own Strava API application; Strava requires a subscription to create one.

1. Open [Strava's API settings](https://www.strava.com/settings/api) and create an application.
   Set **Authorization Callback Domain** to `localhost`.
2. In velo^orbit, press **Connect…** beside Strava and enter its **Client ID** and **Client Secret**.
3. In the browser that opens, log in to Strava and allow uploads.

![Connecting Strava](../images/app/account-dialog-strava.png)

## Uploading

Open a ride from **History**, or choose **View details** on the finish summary. Press the
up arrow (**Upload**) beside the title and choose your account. After uploading, the same
menu opens the ride on that service.

Enable **Upload automatically** beside an account to upload when you press **Done** on a
ride summary. If an upload fails, try again later from History.

Strava does not accept photos from other apps, so you add them there. Once your ride is uploaded,
velo^orbit opens it on Strava and the folder with its pictures: drag them onto **Media** and press
**Save**. To turn this off, untick **Add the pictures on Strava after the upload** on a ride's summary.

For Garmin Connect, TrainingPeaks or Komoot, choose **Export FIT file** and import that file
on the service you use.

## Privacy

Account access is saved with your rider on this device. If you sync your data and want to
keep account access separate, follow the
[account exclusions](Syncing-between-devices.md#keep-account-credentials-local)
before the first sync.
