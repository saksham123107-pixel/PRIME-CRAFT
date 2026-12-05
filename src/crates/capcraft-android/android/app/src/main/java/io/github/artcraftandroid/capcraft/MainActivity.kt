package io.github.artcraftandroid.capcraft

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.core.content.IntentCompat
import io.github.artcraftandroid.capcraft.engine.userMessage
import io.github.artcraftandroid.capcraft.ui.CapCraftTheme
import io.github.artcraftandroid.capcraft.ui.Palette
import io.github.artcraftandroid.capcraft.ui.Type
import io.github.artcraftandroid.capcraft.ui.editor.EditorScreen
import io.github.artcraftandroid.capcraft.ui.home.HomeScreen

/** Where the app is. */
sealed interface Screen {
    data object Home : Screen
    /** The editor on a project; [incoming] are files to add to its main track first. */
    data class Editor(val path: String, val incoming: List<Uri> = emptyList(), val then: String? = null) : Screen
}

class MainActivity : ComponentActivity() {
    /** Files shared to the app while it runs, for the home screen to turn into a project. */
    private val shared = mutableStateOf<List<Uri>>(emptyList())

    /**
     * Asks to post notifications, once, at start-up.
     *
     * Android 13 and later drop every notification an app posts until it is
     * granted, so without this the update news and announcements were built,
     * considered posted, and thrown away - which is exactly how an app ends up
     * "not showing any notification". `rememberLauncherForActivityResult`
     * is not available before the composition, and this must not wait for a
     * screen, so the request goes through the activity's own API.
     */
    private val notificationRequest = registerForActivityResult(
        androidx.activity.result.contract.ActivityResultContracts.RequestPermission(),
    ) { /* either way the app works; the home screen carries the same news */ }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.BLACK),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.BLACK),
        )
        super.onCreate(savedInstanceState)
        shared.value = sharedUris(intent)
        handleUpdate(intent)
        askToNotify()
        val app = application as CapCraftApplication
        setContent {
            CapCraftTheme {
                var ready by remember { mutableStateOf<Result<Unit>?>(null) }
                LaunchedEffect(Unit) {
                    ready = app.engine.await()
                    // A new version is checked for once the app is usable, not
                    // before: this request is never on the way of the editor.
                    io.github.artcraftandroid.capcraft.engine.Updates.check(this@MainActivity)
                    // Announced every open, not once a day: an announcement is
                    // a few hundred bytes and a day-old one is no use.
                    io.github.artcraftandroid.capcraft.engine.Updates.checkNotices(this@MainActivity)
                }
                when (val r = ready) {
                    null -> Loading()
                    else -> r.fold(
                        onSuccess = { App(shared.value) { shared.value = emptyList() } },
                        onFailure = { Failed(it.userMessage) },
                    )
                }
            }
        }
    }

    /** Asks for the notification permission when it has never been granted. */
    private fun askToNotify() {
        if (android.os.Build.VERSION.SDK_INT < 33) return
        if (io.github.artcraftandroid.capcraft.engine.Updates.canNotify(this)) return
        runCatching { notificationRequest.launch(android.Manifest.permission.POST_NOTIFICATIONS) }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        shared.value = sharedUris(intent)
        handleUpdate(intent)
    }

    /**
     * A tap on an update notification, handled once.
     *
     * "A new version is out" opens the app, where the offer is on the home
     * screen with its size and a Get button. "Ready to install" carries the
     * APK's path and goes straight to Android's installer, which asks the
     * person itself.
     */
    private fun handleUpdate(intent: Intent?) {
        if (intent?.action != io.github.artcraftandroid.capcraft.engine.Updates.ACTION_GET_UPDATE) return
        // Cleared so a rotation does not install the same APK again.
        intent.action = null
        val path = intent.getStringExtra("apk") ?: return
        runCatching { io.github.artcraftandroid.capcraft.engine.Updates.install(this, java.io.File(path)) }
    }

    private fun sharedUris(intent: Intent?): List<Uri> {
        intent ?: return emptyList()
        return when (intent.action) {
            Intent.ACTION_SEND -> listOfNotNull(IntentCompat.getParcelableExtra(intent, Intent.EXTRA_STREAM, Uri::class.java))
            Intent.ACTION_SEND_MULTIPLE ->
                IntentCompat.getParcelableArrayListExtra(intent, Intent.EXTRA_STREAM, Uri::class.java).orEmpty()
            else -> emptyList()
        }
    }
}

@Composable
private fun App(shared: List<Uri>, consumeShared: () -> Unit) {
    var screen by remember { mutableStateOf<Screen>(Screen.Home) }
    Box(Modifier.fillMaxSize()) {
        when (val s = screen) {
            Screen.Home -> HomeScreen(
                shared = shared,
                consumeShared = consumeShared,
                open = { path, incoming, then -> screen = Screen.Editor(path, incoming, then) },
            )
            is Screen.Editor -> EditorScreen(
                path = s.path,
                incoming = s.incoming,
                then = s.then,
                close = { screen = Screen.Home },
            )
        }
        io.github.artcraftandroid.capcraft.ui.common.MediaPickerHost()
    }
}

@Composable
private fun Loading() {
    Box(Modifier.fillMaxSize().background(Palette.Black), contentAlignment = Alignment.Center) {
        CircularProgressIndicator(color = Palette.Accent)
    }
}

@Composable
private fun Failed(message: String) {
    Box(Modifier.fillMaxSize().background(Palette.Black), contentAlignment = Alignment.Center) {
        Text("The editor could not start: $message", style = Type.Body)
    }
}
