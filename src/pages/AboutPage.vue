<!--
AboutPage.vue - "Über Iron Thread": Name, Version, Autor, Lizenz (MIT).
Bietet einen Link zur Lizenzen-/Dependencies-Seite.
-->
<template>
  <q-page class="column items-center page-content">
    <q-card class="glass border-radius-all about-card q-pa-lg">
      <div class="about-overview">
        <div class="about-details">
          <div class="column items-center q-gutter-sm">
            <img src="/icons/favicon-128x128.png" alt="Iron Thread" class="about-logo" />
            <div class="text-h5 text-weight-bold">Iron Thread</div>
            <div class="text-caption text-muted">{{ t('about.version') }} {{ version }}</div>
            <div class="text-body2 text-center text-muted">{{ t('about.description') }}</div>
          </div>

          <q-list class="q-mt-md">
            <q-item>
              <q-item-section side><q-icon name="person" color="primary" /></q-item-section>
              <q-item-section>
                <q-item-label caption>{{ t('about.author') }}</q-item-label>
                <q-item-label>Tim Gröger</q-item-label>
              </q-item-section>
            </q-item>
            <q-item>
              <q-item-section side><q-icon name="gavel" color="primary" /></q-item-section>
              <q-item-section>
                <q-item-label caption>{{ t('about.license') }}</q-item-label>
                <q-item-label>{{ t('about.mitTitle') }}</q-item-label>
              </q-item-section>
            </q-item>
            <q-item>
              <q-item-section side><q-icon name="copyright" color="primary" /></q-item-section>
              <q-item-section>
                <q-item-label caption>{{ t('about.copyright') }}</q-item-label>
                <q-item-label>© 2026 Tim Gröger</q-item-label>
              </q-item-section>
            </q-item>
          </q-list>
        </div>

        <div class="about-actions">
          <q-btn
            class="glass-btn glass-bg-primary glass-text border-radius-all full-width"
            :label="t('about.showLicenses')"
            icon="article"
            no-caps
            @click="router.push({ name: 'licenses' })"
          />

          <div class="column q-gutter-sm">
            <q-btn
              class="glass-btn glass border-radius-all full-width"
              :label="t('about.privacy')"
              icon="privacy_tip"
              no-caps
              @click="openExternal(privacyUrl)"
            />
            <q-btn
              class="glass-btn glass border-radius-all full-width"
              :label="t('about.support')"
              icon="help_outline"
              no-caps
              @click="openExternal(supportUrl)"
            />
            <q-btn
              class="glass-btn glass border-radius-all full-width"
              :label="t('about.exportLogs')"
              icon="bug_report"
              no-caps
              @click="exportLogs"
            />
          </div>
          <p class="text-caption text-muted q-mt-sm">{{ t('about.publicSupportWarning') }}</p>
        </div>
      </div>

      <q-expansion-item
        class="glass border-radius-all about-license"
        :label="t('about.mitTitle')"
        icon="description"
      >
        <pre class="mit-text">{{ mitText }}</pre>
      </q-expansion-item>
    </q-card>
  </q-page>
</template>

<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { useRouter } from 'vue-router';
import { getVersion } from '@tauri-apps/api/app';
import { Notify } from 'quasar';
import { openUrl } from '@tauri-apps/plugin-opener';
import { shareDebugLogs } from 'src/utils';
import { isNativeDesktop } from 'src/utils/nativeDesktop';
import { saveDebugLogsToFile } from 'src/utils/desktopDiagnostics';

const { t } = useI18n();
const router = useRouter();
const privacyUrl = 'https://crimsen.github.io/iron_thread/privacy.html';
const supportUrl = 'https://github.com/crimsen/iron_thread/issues';
const openExternal = async (url: string) => {
  try {
    await openUrl(url);
  } catch {
    Notify.create({ type: 'negative', message: t('about.openLinkFailed') });
  }
};

/** Export the log files: save to a chosen file on desktop, else open the share sheet. */
const exportLogs = async () => {
  try {
    if (isNativeDesktop()) {
      const path = await saveDebugLogsToFile();
      // A cancelled save dialog (`null`) shows no toast.
      if (path) Notify.create({ type: 'positive', message: t('fileActions.saved') });
      return;
    }
    const path = await shareDebugLogs();
    if (!path) Notify.create({ type: 'negative', message: t('about.exportLogsFailed') });
  } catch {
    Notify.create({ type: 'negative', message: t('about.exportLogsFailed') });
  }
};

/** App version, read from the Tauri bundle (falls back in non-Tauri contexts). */
const version = ref('');

onMounted(async () => {
  try {
    version.value = await getVersion();
  } catch {
    version.value = '0.1.0';
  }
});

/** The MIT license text (mirrors the repository's LICENSE file). */
const mitText = `MIT License

Copyright (c) 2026 Tim Gröger

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;
</script>

<style lang="scss" scoped>
.about-card {
  width: 100%;
  max-width: 880px;
  container-type: inline-size;
}
.about-overview {
  display: grid;
  gap: 24px;
}
.about-actions {
  display: grid;
  align-content: start;
  gap: 12px;
}
.about-license {
  margin-top: 24px;
}
.about-logo {
  width: 96px;
  height: 96px;
  border-radius: var(--it-radius);
}
.mit-text {
  white-space: pre-wrap;
  font-family: inherit;
  font-size: 0.8rem;
  color: var(--it-text-muted);
  margin: 0;
  padding: 8px 12px;
}

@container (min-width: 680px) {
  .about-overview {
    grid-template-columns: minmax(0, 1.15fr) minmax(240px, 0.85fr);
    align-items: start;
  }
}
</style>
