package io.github.artcraftandroid.capcraft.ui.editor.panels

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import io.github.artcraftandroid.capcraft.ui.Glyph
import io.github.artcraftandroid.capcraft.ui.LucideIcons
import io.github.artcraftandroid.capcraft.ui.Palette
import io.github.artcraftandroid.capcraft.ui.Type
import io.github.artcraftandroid.capcraft.core.providers
import io.github.artcraftandroid.capcraft.ui.editor.EditorViewModel

/**
 * The AI editor: one sentence about the video, and the engine makes the edits.
 *
 * What it is told - the behaviour, the editing guide and every command the app
 * accepts - is the `prime-mcp` crate's, built from the engine's own command
 * list. So this sheet is only the prompt box: the AI's vocabulary grows when
 * the engine's does, without a second list here to fall behind.
 *
 * An answer arrives as one undo step, so a prompt that spoils the edit is
 * taken back with a single Undo, exactly like a drag.
 */
@Composable
fun AiPanel(vm: EditorViewModel) {
    val keyboard = LocalSoftwareKeyboardController.current
    var prompt by remember {
        mutableStateOf(
            "Trim the first clip to five seconds, " +
                "add the Teal and Orange look, and fade the last clip out over the last second",
        )
    }
    var configuring by remember { mutableStateOf(false) }
    // The model's settings, typed here and remembered when the sheet closes:
    // one settings write for the sitting, not one per letter.
    // The providers the app knows by name, from the core, so the list cannot
    // drift from the endpoints the code can actually reach.
    val providerList = remember { runCatching { providers() }.getOrDefault(emptyList()) }
    var url by remember(vm.aiUrl) { mutableStateOf(vm.aiUrl) }
    var model by remember(vm.aiModel) { mutableStateOf(vm.aiModel) }
    var key by remember(vm.aiKey) { mutableStateOf(vm.aiKey) }
    var account by remember(vm.aiAccount) { mutableStateOf(vm.aiAccount) }
    // Kept as it is typed. Saving only on Done lost the key whenever the sheet
    // was closed any other way - the back gesture, a tap outside, the editor
    // behind it - and the next prompt then asked for a key the person had
    // already pasted. That is a bad trade for one small write per keystroke:
    // the file is a handful of strings.
    val keep: () -> Unit = { vm.aiConfigure(url, model, key, account) }

    PanelFrame(
        title = "AI Editor",
        vm = vm,
        height = 300.dp,
        titleOnTop = true,
        onDone = {
            keep()
            vm.panel = null
        },
    ) {
        Column(
            Modifier
                .fillMaxWidth()
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 12.dp, vertical = 10.dp),
        ) {
            // What to ask for. The hint stays until the person types over it.
            Row(
                Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .background(Color(0xFF2E2E2E))
                    .padding(10.dp),
                verticalAlignment = Alignment.Top,
            ) {
                BasicTextField(
                    value = prompt,
                    onValueChange = { prompt = it },
                    textStyle = Type.Body.copy(color = Palette.Text, fontSize = 14.sp),
                    cursorBrush = SolidColor(Palette.Accent),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Default),
                    modifier = Modifier.weight(1f).heightIn(min = 54.dp),
                )
                Spacer(Modifier.width(8.dp))
                // One prompt at a time: a second tap while the first is out
                // would edit the project twice from the same text.
                val ready = prompt.isNotBlank() && !vm.aiThinking
                Box(
                    Modifier
                        .size(38.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(if (ready) Palette.Accent else Color(0xFF3A3A3A))
                        .clickable(enabled = ready) {
                            keyboard?.hide()
                            vm.aiEdit(prompt)
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Glyph(LucideIcons.WandSparkles, if (ready) Color.Black else Palette.TextSecondary, size = 20.dp, description = "Edit with AI")
                }
            }

            Spacer(Modifier.height(10.dp))

            // What went wrong, in full: the service's own words are the
            // diagnosis, and a toast cannot be read back.
            val error = vm.aiError
            if (error != null && !vm.aiThinking) {
                Text(
                    error,
                    style = Type.Small.copy(color = Color(0xFFFF7A7A), fontSize = 12.sp),
                    modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp))
                        .background(Color(0x33FF5A5A)).padding(8.dp),
                )
                Spacer(Modifier.height(8.dp))
            }

            // Where things stand: thinking, what the model said, or what it can do.
            val said = vm.aiSaid
            Text(
                when {
                    vm.aiThinking -> "Editing…"
                    said != null -> said
                    else -> "Say what to change: trims, looks, motion, captions, sound. Every tool the editor has is the AI's too."
                },
                style = Type.Small.copy(
                    color = if (said != null && !vm.aiThinking) Palette.Text else Palette.TextSecondary,
                    fontSize = 12.sp,
                ),
            )

            // Which model actually answered: a retired one is passed over, and
            // that is worth seeing rather than guessing at.
            val used = vm.aiModelUsed
            if (used != null && !vm.aiThinking) {
                Spacer(Modifier.height(2.dp))
                // The model, the rounds, and the size of the biggest request:
                // a refusal about size is answered by a number, not a guess,
                // and the person can send this line instead of describing it.
                val size = if (vm.aiLargestRequest > 1024) {
                    "${vm.aiLargestRequest / 1024} KB"
                } else {
                    "${vm.aiLargestRequest} bytes"
                }
                Text(
                    "answered by $used · ${vm.aiRounds} round(s) · largest request $size",
                    style = Type.Small.copy(color = Palette.TextSecondary, fontSize = 11.sp),
                )
            }

            // No key, no AI: said here, where it can be acted on, rather than
            // as a provider's refusal a minute after tapping the wand.
            // An account id, where the endpoint wants one, is as needed as the
            // key: both are this app asking for something once instead of
            // failing after the round trip.
            val wantsAccount = url.contains("{account}")
            val needsKey = key.isBlank() || (wantsAccount && account.isBlank())
            Spacer(Modifier.height(6.dp))
            Box(Modifier.clickable { configuring = !configuring }) {
                Text(
                    when {
                        needsKey -> "Set up the AI (needs a key)"
                        configuring -> "Hide the model's settings"
                        else -> "Change the model"
                    },
                    style = Type.Small.copy(
                        color = if (needsKey) Palette.Accent else Palette.TextSecondary,
                        fontSize = 12.sp,
                    ),
                )
            }

            if (configuring) {
                Spacer(Modifier.height(8.dp))
                Text(
                    "Pick a provider, paste its key. Groq is free and answers fastest; Cloudflare " +
                        "has a daily free allowance and asks for an account id as well. Any " +
                        "OpenAI-compatible endpoint works.",
                    style = Type.Small.copy(color = Palette.TextSecondary, fontSize = 11.sp),
                )
                Spacer(Modifier.height(6.dp))
                // Named providers first: a URL and a model id are the two
                // things that make this feel like configuration work.
                Row(
                    Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    providerList.forEach { provider ->
                        val chosen = vm.aiUrl.trim() == provider.url
                        Box(
                            Modifier.clip(RoundedCornerShape(8.dp))
                                .background(if (chosen) Palette.Accent else Color(0xFF2E2E2E))
                                .clickable {
                                    url = provider.url
                                    model = provider.model
                                    keep()
                                }
                                .padding(horizontal = 10.dp, vertical = 7.dp),
                        ) {
                            Text(
                                provider.name,
                                style = Type.Small.copy(
                                    color = if (chosen) Color.Black else Palette.Text,
                                    fontSize = 12.sp,
                                ),
                            )
                        }
                    }
                }
                Spacer(Modifier.height(8.dp))
                // Cloudflare's account id is part of the address, not a header,
                // so it is a field of its own - and only for providers whose
                // URL has a slot for it.
                val accountHint = providerList
                    .firstOrNull { it.url.trim() == url.trim() }
                    ?.accountHint
                    .orEmpty()
                if (accountHint.isNotEmpty()) {
                    Field("Account", accountHint, account) {
                        account = it
                        keep()
                    }
                }
                Field("Key", "paste the provider's key", key) {
                    key = it
                    keep()
                }
                Field("Endpoint", "https://…/v1/chat/completions", url) {
                    url = it
                    keep()
                }
                Field("Model", "the provider's model id", model) {
                    model = it
                    keep()
                }
                Spacer(Modifier.height(6.dp))
                Text(
                    "Your key stays on this phone, in the app's own settings. It is sent only to " +
                        "the endpoint above - and never to anywhere else, this app has no server " +
                        "of its own to pass it to.",
                    style = Type.Small.copy(color = Palette.TextSecondary, fontSize = 11.sp),
                )
                // The question that comes up every time: can this editor be
                // driven from outside? The honest answer is Android's own rule,
                // said here rather than discovered by trying it.
                Spacer(Modifier.height(6.dp))
                Text(
                    "OpenCode, MCP or another app cannot drive this editor. Android keeps each " +
                        "app in its own space, and this one publishes no port and no service, " +
                        "so nothing else on the phone - or on your computer - can reach it. " +
                        "The AI Editor runs the model itself; the endpoint above is the only " +
                        "thing it talks to.",
                    style = Type.Small.copy(color = Palette.TextSecondary, fontSize = 11.sp),
                )
            }
        }
    }
}

/** One line of the model's settings: its name, and the box to type it in. */
@Composable
private fun Field(label: String, hint: String, value: String, onChange: (String) -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(vertical = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(label, style = Type.Small.copy(color = Palette.TextSecondary, fontSize = 12.sp), modifier = Modifier.width(64.dp))
        Box(
            Modifier.weight(1f).clip(RoundedCornerShape(8.dp)).background(Color(0xFF2E2E2E)).padding(horizontal = 10.dp, vertical = 8.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            if (value.isEmpty()) Text(hint, style = Type.Small.copy(color = Palette.TextSecondary, fontSize = 12.sp), maxLines = 1)
            BasicTextField(
                value = value,
                onValueChange = onChange,
                singleLine = true,
                textStyle = Type.Small.copy(color = Palette.Text, fontSize = 12.sp),
                cursorBrush = SolidColor(Palette.Accent),
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}
