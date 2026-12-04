package io.github.artcraftandroid.capcraft.engine

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat
import io.github.artcraftandroid.capcraft.core.Notice
import io.github.artcraftandroid.capcraft.core.Release
import io.github.artcraftandroid.capcraft.core.abiOfVersionCode
import io.github.artcraftandroid.capcraft.core.checkUpdate
import io.github.artcraftandroid.capcraft.core.downloadUpdate
import io.github.artcraftandroid.capcraft.core.readNotices
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * New versions of the app, from the releases page.
 *
 * The APKs are published on GitHub Releases, so the app asks that page rather
 * than a server of its own. What it does with the answer is the app's rule:
 *
 * - it only ever *offers*. A video editor downloading and installing itself
 *   without being asked is how an app breaks someone's project, so the
 *   install is a tap, and Android's own installer asks again.
 * - a check that fails is silent. No network, a rate limit and no new version
 *   are the same thing: nothing appears, and the app opens as usual.
 * - it is checked at most once a day, and remembered in the app's settings.
 */
object Updates {
    /** Where the version last seen, and what the app is running, are kept. */
    private const val SETTINGS = "capcraft-settings"
    private const val SEEN_TAG = "updateSeenTag"
    private const val LAST_CHECK = "updateLastCheckMs"
    private const val CHANNEL = "updates"
    /** A second channel, so someone can silence announcements without losing update news. */
    private const val NOTICE_CHANNEL = "notices"
    /** The notice ids this phone has already shown, newest last. */
    private const val SEEN_NOTICES = "noticeSeenIds"

    /** How long a check is trusted: a new release is not worth a request a minute. */
    private const val EVERY_MS = 24 * 60 * 60 * 1000L

    /** Where checks run: off the main thread, and not tied to a screen. */
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    /** The newest notice this phone has not shown yet, for the home screen. */
    @Volatile
    var notice: Notice? = null
        private set

    /** The release worth offering, or null. Kept so a screen can read it without a request. */
    @Volatile
    var available: Release? = null
        private set

    /** The version name this app is running, as the build stamped it. */
    fun installedName(context: Context): String = runCatching {
        context.packageManager.getPackageInfo(context.packageName, 0).versionName
    }.getOrNull().orEmpty()

    /** The version code this app is running; the ABI is in its last digit. */
    fun installedCode(context: Context): Long = runCatching {
        val info = context.packageManager.getPackageInfo(context.packageName, 0)
        if (Build.VERSION.SDK_INT >= 28) info.longVersionCode else @Suppress("DEPRECATION") info.versionCode.toLong()
    }.getOrNull() ?: 0L

    /** The action a notification's tap carries, so the app can start the download. */
    const val ACTION_GET_UPDATE = "io.github.artcraftandroid.capcraft.GET_UPDATE"

    /**
     * Fetches the offered version, from anywhere the person asked for it - the
     * notification's tap, or the offer on the home screen.
     *
     * Says when it is done, because the install is a separate step the person
     * takes, and a download with no end in sight looks like nothing happening.
     */
    fun get(context: Context, scope: CoroutineScope, onDone: (Result<File>) -> Unit) {
        val release = available ?: return
        scope.launch {
            val result = runCatching { download(context, release) }
            onDone(result)
            result.onSuccess { file -> ready(context, release, file) }
        }
    }

    /** Posts the "downloaded, tap to install" note for [file]. */
    fun ready(context: Context, release: Release, file: File) {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && manager.getNotificationChannel(CHANNEL) == null) {
            manager.createNotificationChannel(
                NotificationChannel(CHANNEL, "New versions", NotificationManager.IMPORTANCE_DEFAULT),
            )
        }
        if (Build.VERSION.SDK_INT >= 33 &&
            androidx.core.content.ContextCompat.checkSelfPermission(context, android.Manifest.permission.POST_NOTIFICATIONS) !=
            android.content.pm.PackageManager.PERMISSION_GRANTED
        ) {
            return
        }
        val install = Intent(context, Class.forName("io.github.artcraftandroid.capcraft.MainActivity"))
            .setAction(ACTION_GET_UPDATE)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            .putExtra("apk", file.absolutePath)
        val tap = PendingIntent.getActivity(
            context,
            1,
            install,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        runCatching {
            manager.notify(
                1002,
                NotificationCompat.Builder(context, CHANNEL)
                    .setSmallIcon(android.R.drawable.stat_sys_download_done)
                    .setContentTitle("PRIME CRAFT ${release.name} is ready")
                    .setContentText("Tap to install it")
                    .setAutoCancel(true)
                    .setContentIntent(tap)
                    .build(),
            )
        }
    }

    /** Whether a check is due: never checked, or not today. */
    private fun due(context: Context): Boolean {
        val last = context.getSharedPreferences(SETTINGS, Context.MODE_PRIVATE).getLong(LAST_CHECK, 0L)
        return System.currentTimeMillis() - last > EVERY_MS
    }

    /**
     * Looks for a new version, and says so once per version.
     *
     * Runs off the main thread on the app's own scope: it may take a second,
     * and nothing in the app waits for it.
     */
    fun check(context: Context) {
        if (!due(context)) return
        val app = context.applicationContext
        val code = installedCode(app)
        if (code <= 0) return
        // The ABI the build stamped into the version code decides which APK
        // this phone may install; the core says which, from the same digit.
        val abi = abiOfVersionCode(code.toUInt()) ?: nativeAbi()
        scope.launch {
            val found = withContext(Dispatchers.IO) { runCatching { checkUpdate(code.toUInt(), abi) }.getOrNull() }
            app.getSharedPreferences(SETTINGS, Context.MODE_PRIVATE).edit()
                .putLong(LAST_CHECK, System.currentTimeMillis())
                .apply()
            val release = found ?: return@launch
            available = release
            val prefs = app.getSharedPreferences(SETTINGS, Context.MODE_PRIVATE)
            // One notification per version, not one per check.
            if (prefs.getString(SEEN_TAG, null) == release.tag) return@launch
            prefs.edit().putString(SEEN_TAG, release.tag).apply()
            notify(app, release)
        }
    }

    /**
     * Reads the announcements file, and shows the newest one this phone has not
     * seen.
     *
     * Every open, because it is a few hundred bytes of static text from
     * GitHub's CDN - the cost of asking is nothing next to a day-old
     * announcement. One notice per open, so several published at once are read
     * one at a time instead of as a wall.
     */
    fun checkNotices(context: Context) {
        val app = context.applicationContext
        scope.launch {
            val all = withContext(Dispatchers.IO) { runCatching { readNotices() }.getOrNull() }.orEmpty()
            if (all.isEmpty()) return@launch
            val prefs = app.getSharedPreferences(SETTINGS, Context.MODE_PRIVATE)
            val seen = prefs.getStringSet(SEEN_NOTICES, emptySet()).orEmpty()
            val next = all.firstOrNull { it.id !in seen } ?: return@launch
            notice = next
            // Kept before it is shown: a notice shown twice is worse than one
            // missed, and the id is what makes that true.
            prefs.edit().putStringSet(SEEN_NOTICES, seen + next.id).apply()
            notifyNotice(app, next)
        }
    }

    /** Says a notice exists; tapping opens the app, where it is on the home screen. */
    private fun notifyNotice(context: Context, notice: Notice) {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && manager.getNotificationChannel(NOTICE_CHANNEL) == null) {
            manager.createNotificationChannel(
                NotificationChannel(NOTICE_CHANNEL, "Announcements", NotificationManager.IMPORTANCE_DEFAULT),
            )
        }
        if (Build.VERSION.SDK_INT >= 33 &&
            androidx.core.content.ContextCompat.checkSelfPermission(context, android.Manifest.permission.POST_NOTIFICATIONS) !=
            android.content.pm.PackageManager.PERMISSION_GRANTED
        ) {
            // the home screen still shows it; nothing is lost by being silent
            return
        }
        val tap = PendingIntent.getActivity(
            context,
            2,
            Intent(context, Class.forName("io.github.artcraftandroid.capcraft.MainActivity"))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        runCatching {
            manager.notify(
                1003,
                NotificationCompat.Builder(context, NOTICE_CHANNEL)
                    .setSmallIcon(android.R.drawable.stat_notify_chat)
                    .setContentTitle(notice.title.ifEmpty { "PRIME CRAFT" })
                    .setContentText(notice.body)
                    .setStyle(NotificationCompat.BigTextStyle().bigText(notice.body))
                    .setAutoCancel(true)
                    .setContentIntent(tap)
                    .build(),
            )
        }
    }

    /** The ABI of the library actually loaded, for a build that packaged several. */
    private fun nativeAbi(): String = runCatching {
        System.getProperty("os.arch").orEmpty()
    }.getOrNull().let { arch ->
        when {
            arch == null -> "arm64-v8a"
            arch.contains("aarch64") || arch.contains("arm64") -> "arm64-v8a"
            // a 32-bit ARM process on a 64-bit phone is still a 32-bit install
            arch.startsWith("arm") -> "armeabi-v7a"
            arch.contains("86") -> "x86_64"
            else -> "arm64-v8a"
        }
    }

    /** Says a new version exists; tapping downloads it. */
    private fun notify(context: Context, release: Release) {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        // Channels arrived in Android 8.0 (API 26); older phones draw the
        // notification without one.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && manager.getNotificationChannel(CHANNEL) == null) {
            manager.createNotificationChannel(
                NotificationChannel(CHANNEL, "New versions", NotificationManager.IMPORTANCE_DEFAULT),
            )
        }
        // Android 13 (API 33) asks before an app may post; without the
        // permission the app is still silent rather than broken, and the
        // update is offered on the home screen instead.
        if (Build.VERSION.SDK_INT >= 33 &&
            androidx.core.content.ContextCompat.checkSelfPermission(context, android.Manifest.permission.POST_NOTIFICATIONS) !=
            android.content.pm.PackageManager.PERMISSION_GRANTED
        ) {
            return
        }
        // The tap starts the download in the app. A browser would make the
        // person find the right APK for their phone and install it by hand,
        // which is the step that goes wrong.
        val open = PendingIntent.getActivity(
            context,
            0,
            Intent(context, Class.forName("io.github.artcraftandroid.capcraft.MainActivity"))
                .setAction(ACTION_GET_UPDATE)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        // the binding is unsigned (Rust `u64`); megabytes in a sentence are not
        val bytes = release.size.toLong()
        val size = if (bytes > 0) " · ${bytes / (1024 * 1024)} MB" else ""
        runCatching {
            manager.notify(
                1001,
                NotificationCompat.Builder(context, CHANNEL)
                    .setSmallIcon(android.R.drawable.stat_sys_download_done)
                    .setContentTitle("PRIME CRAFT ${release.name} is out")
                    .setContentText("Tap to get the new version$size")
                    .setAutoCancel(true)
                    .setContentIntent(open)
                    .build(),
            )
        }
    }

    /**
     * Downloads the APK for `release` into the app's own cache, for Android's
     * installer to read.
     *
     * Returns the file, or throws with what went wrong. The caller passes it to
     * [install]; nothing here installs anything.
     */
    suspend fun download(context: Context, release: Release): File = withContext(Dispatchers.IO) {
        val dir = File(context.cacheDir, "updates").apply { mkdirs() }
        // Old downloads are dead weight in a cache the engine also uses.
        dir.listFiles()?.forEach { it.delete() }
        val target = File(dir, "prime-craft-${release.name}.apk")
        // The engine's own HTTP client, which the app already carries for the
        // AI editor and for fetching models: no second stack in the APK.
        val path = downloadUpdate(release.apk, target.absolutePath, release.size)
        if (path.isEmpty()) throw java.io.IOException("The download did not finish.")
        File(path)
    }

    /** Hands [apk] to Android's installer, which asks the person itself. */
    fun install(context: Context, apk: File) {
        val uri = androidx.core.content.FileProvider.getUriForFile(context, "${context.packageName}.files", apk)
        val intent = Intent(Intent.ACTION_VIEW)
            .setDataAndType(uri, "application/vnd.android.package-archive")
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        context.startActivity(intent)
    }
}
