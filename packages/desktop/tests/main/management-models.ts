import type { ManagementPreferences } from '../../src/generated/protocol.ts';

/** Model installation commands and their in-memory download state. */
export function createModelBridge(preferences: ManagementPreferences) {
  const audiveris = {
    descriptionKey: 'omrLocalLicense',
    supported: true,
    installed: false,
    installedVersion: null,
    targetVersion: '5.11.0',
    updateAvailable: false,
    downloading: false,
    progress: 0,
    error: null,
    cleanupError: null,
  };
  const audiverisLanguages = ['eng', 'chi_sim'].map((language) => ({
    language,
    descriptionKey:
      language === 'eng'
        ? 'omrLanguageEnglishInstalledDescription'
        : 'omrLanguageChineseInstalledDescription',
    enabled: false,
    installed: false,
    installedVersion: null,
    targetVersion: '4.1.0',
    updateAvailable: false,
    downloading: false,
    progress: 0,
    error: null,
  }));
  const mobimml = {
    descriptionKey: 'mobimmlPianoDescription',
    supported: true,
    enabled: false,
    installed: false,
    downloading: false,
    progress: 0,
    error: null as string | null,
    cleanupError: null,
  };
  const beatThis = {
    descriptionKey: 'beatThisDescription',
    recommended: false,
    supported: true,
    enabled: false,
    installed: false,
    downloading: false,
    progress: 0,
    error: null as string | null,
    cleanupError: null,
  };
  const duet = {
    sizeBytes: 425976994,
    descriptionKey: 'duetDescription',
    recommended: false,
    supported: true,
    enabled: false,
    installed: false,
    downloading: false,
    progress: 0,
    error: null as string | null,
    cleanupError: null,
  };
  const dettato = {
    ...duet,
    recommended: true,
    descriptionKey: 'dettatoDescription',
    sizeBytes: 182369667,
  };
  const scnet = {
    ...duet,
    recommended: false,
    descriptionKey: 'scnetDescription',
    sizeBytes: 42826832,
    targetSource: 'ossia-music/scnet-onnx',
  };
  const transkun = {
    ...duet,
    recommended: true,
    descriptionKey: 'transkunDescription',
    sizeBytes: 58166356,
    targetSource: 'ossia-music/transkun-onnx',
  };
  const basicPitch = {
    ...duet,
    recommended: false,
    descriptionKey: 'basicPitchDescription',
    sizeBytes: 230444,
    targetSource: 'ossia-music/basic-pitch-onnx',
  };
  const rosvot = {
    ...duet,
    recommended: false,
    descriptionKey: 'rosvotDescription',
    sizeBytes: 279889237,
    targetSource: 'ossia-music/rosvot-onnx',
  };
  const copisteria = {
    descriptionKey: 'copisteriaDescription',
    supported: true,
    enabled: false,
    installed: false,
    downloading: false,
    progress: 0,
    error: null as string | null,
    cleanupError: null,
  };
  const homr = {
    descriptionKey: 'homrDescription',
    supported: true,
    enabled: false,
    installed: false,
    installedVersion: null,
    targetVersion: '0.7.1',
    downloadSize: 139_320_462,
    installedSize: 157_528_486,
    updateAvailable: false,
    downloading: false,
    progress: 0,
    error: null as string | null,
    cleanupError: null,
  };
  const muscriptor = {
    descriptionKey: 'audioModelDescription',
    model: 'medium-fp8',
    installedModels: [] as string[],
    supported: true,
    enabled: false,
    installed: false,
    downloading: false,
    progress: 0,
    error: null as string | null,
    models: ['small-fp32', 'medium-fp8', 'medium-fp16'].map((model) => ({
      model,
      recommended: model === 'medium-fp8',
      enabled: model === 'medium-fp8',
      installed: false,
      downloading: false,
      waiting: false,
      progress: 0,
      error: null as string | null,
      cleanupError: null,
    })),
  };
  const realesrgan = {
    descriptionKey: 'realesrganDescription',
    supported: true,
    enabled: false,
    models: ['fp32', 'x4-fp32'].map((model) => ({
      model,
      enabled: false,
      installed: false,
      downloading: false,
      waiting: false,
      progress: 0,
      error: null as string | null,
      cleanupError: null,
    })),
  };
  let holdMuscriptorStatus = false;
  let releaseMuscriptorStatus: (() => void) | null = null;
  return {
    holdStatus: () => {
      holdMuscriptorStatus = true;
    },
    statusHeld: () => releaseMuscriptorStatus !== null,
    releaseStatus: () => {
      const release = releaseMuscriptorStatus;
      releaseMuscriptorStatus = null;
      release?.();
      return Boolean(release);
    },
    invoke: async (
      command: string,
      args?: { enabled?: boolean; model?: string; language?: string },
    ) => {
      if (command === 'management_homr_status') return { ...homr };
      if (command === 'management_homr_set_enabled') {
        homr.enabled = Boolean(args?.enabled);
        homr.downloading = homr.enabled && !homr.installed;
        homr.progress = homr.downloading ? 40 : 0;
        homr.error = null;
        return null;
      }
      if (command === 'management_homr_reinstall') {
        homr.downloading = true;
        homr.progress = 40;
        homr.error = null;
        return null;
      }
      if (command === 'management_homr_delete') {
        homr.enabled = false;
        homr.installed = false;
        return null;
      }
      if (command === 'management_copisteria_status') return { ...copisteria };
      if (command === 'management_copisteria_set_enabled') {
        copisteria.enabled = Boolean(args?.enabled);
        copisteria.downloading = copisteria.enabled && !copisteria.installed;
        copisteria.progress = copisteria.downloading ? 40 : 0;
        copisteria.error = null;
        return null;
      }
      if (command === 'management_copisteria_reinstall') {
        copisteria.downloading = true;
        copisteria.progress = 40;
        copisteria.error = null;
        return null;
      }
      if (command === 'management_copisteria_delete') {
        copisteria.enabled = false;
        copisteria.installed = false;
        return null;
      }
      if (command === 'management_beat_this_status') return { ...beatThis };
      if (command === 'management_duet_status') return { ...duet };
      if (command === 'management_duet_set_enabled') {
        duet.enabled = Boolean(args?.enabled);
        duet.downloading = duet.enabled && !duet.installed;
        duet.progress = duet.downloading ? 40 : 0;
        return null;
      }
      if (command === 'management_duet_delete') {
        duet.enabled = false;
        duet.installed = false;
        return null;
      }
      if (command === 'management_dettato_status') return { ...dettato };
      if (command === 'management_dettato_set_enabled') {
        dettato.enabled = Boolean(args?.enabled);
        dettato.downloading = dettato.enabled && !dettato.installed;
        dettato.progress = dettato.downloading ? 40 : 0;
        return null;
      }
      if (command === 'management_dettato_delete') {
        dettato.enabled = false;
        dettato.installed = false;
        return null;
      }
      if (command === 'management_scnet_status') return { ...scnet };
      if (command === 'management_scnet_set_enabled') {
        scnet.enabled = Boolean(args?.enabled);
        scnet.downloading = scnet.enabled && !scnet.installed;
        scnet.progress = scnet.downloading ? 40 : 0;
        return null;
      }
      if (command === 'management_scnet_delete') {
        scnet.enabled = false;
        scnet.installed = false;
        return null;
      }
      if (command === 'management_transkun_status') return { ...transkun };
      if (command === 'management_transkun_set_enabled') {
        transkun.enabled = Boolean(args?.enabled);
        transkun.downloading = transkun.enabled && !transkun.installed;
        transkun.progress = transkun.downloading ? 40 : 0;
        return null;
      }
      if (command === 'management_transkun_delete') {
        transkun.enabled = false;
        transkun.installed = false;
        return null;
      }
      if (command === 'management_basic_pitch_status') return { ...basicPitch };
      if (command === 'management_basic_pitch_set_enabled') {
        basicPitch.enabled = Boolean(args?.enabled);
        basicPitch.downloading = basicPitch.enabled && !basicPitch.installed;
        basicPitch.progress = basicPitch.downloading ? 40 : 0;
        return null;
      }
      if (command === 'management_basic_pitch_delete') {
        basicPitch.enabled = false;
        basicPitch.installed = false;
        return null;
      }
      if (command === 'management_rosvot_status') return { ...rosvot };
      if (command === 'management_rosvot_set_enabled') {
        rosvot.enabled = Boolean(args?.enabled);
        rosvot.downloading = rosvot.enabled && !rosvot.installed;
        rosvot.progress = rosvot.downloading ? 40 : 0;
        return null;
      }
      if (command === 'management_rosvot_delete') {
        rosvot.enabled = false;
        rosvot.installed = false;
        return null;
      }
      if (command === 'management_beat_this_set_enabled') {
        beatThis.enabled = Boolean(args?.enabled);
        beatThis.downloading = beatThis.enabled && !beatThis.installed;
        beatThis.progress = beatThis.downloading ? 40 : 0;
        return null;
      }
      if (command === 'management_beat_this_delete') {
        beatThis.enabled = false;
        beatThis.installed = false;
        return null;
      }
      if (command === 'management_mobimml_piano_status') return { ...mobimml };
      if (command === 'management_mobimml_piano_set_enabled') {
        mobimml.enabled = Boolean(args?.enabled);
        mobimml.downloading = mobimml.enabled && !mobimml.installed;
        mobimml.progress = mobimml.downloading ? 40 : 0;
        return null;
      }
      if (command === 'management_mobimml_piano_cancel') {
        mobimml.downloading = false;
        return null;
      }
      if (command === 'management_mobimml_piano_reinstall') {
        mobimml.downloading = true;
        mobimml.progress = 40;
        return null;
      }
      if (command === 'management_mobimml_piano_delete') {
        mobimml.enabled = false;
        mobimml.installed = false;
        return null;
      }
      if (command === 'management_realesrgan_status') {
        return { ...realesrgan, models: realesrgan.models.map((model) => ({ ...model })) };
      }
      if (command === 'management_realesrgan_set_enabled') {
        realesrgan.enabled = Boolean(args?.enabled);
        for (const model of realesrgan.models) {
          if (!realesrgan.enabled && model.downloading) model.enabled = false;
          model.downloading = realesrgan.enabled && model.enabled && !model.installed;
        }
        return null;
      }
      if (command === 'management_realesrgan_set_model') {
        const model = realesrgan.models.find((item) => item.model === args?.model);
        if (model) {
          model.enabled = Boolean(args?.enabled);
          model.downloading = model.enabled && !model.installed;
          model.progress = model.downloading ? 40 : 0;
        }
        return null;
      }
      if (command === 'management_realesrgan_delete') {
        const model = realesrgan.models.find((item) => item.model === args?.model);
        if (model) {
          model.enabled = false;
          model.installed = false;
        }
        return null;
      }
      if (command === 'management_muscriptor_status') {
        const snapshot = {
          ...muscriptor,
          installedModels: [...muscriptor.installedModels],
          models: muscriptor.models.map((model) => ({ ...model })),
        };
        if (holdMuscriptorStatus) {
          holdMuscriptorStatus = false;
          await new Promise<void>((resolve) => {
            releaseMuscriptorStatus = resolve;
          });
        }
        return snapshot;
      }
      if (command === 'management_muscriptor_set_model') {
        const model = muscriptor.models.find((item) => item.model === args?.model);
        if (model) {
          model.enabled = Boolean(args?.enabled);
          model.downloading = model.enabled && !model.installed;
          model.progress = model.downloading ? 40 : 0;
        }
        return null;
      }
      if (command === 'management_muscriptor_set_enabled') {
        muscriptor.enabled = Boolean(args?.enabled);
        for (const model of muscriptor.models) {
          if (!muscriptor.enabled && model.downloading) model.enabled = false;
          model.downloading = muscriptor.enabled && model.enabled && !model.installed;
          model.progress = model.downloading ? 40 : 0;
        }
        return null;
      }
      if (command === 'management_muscriptor_reinstall') {
        const model = muscriptor.models.find((item) => item.model === args?.model);
        if (model) {
          model.downloading = true;
          model.progress = 40;
          model.error = null;
        }
        return null;
      }
      if (command === 'management_muscriptor_cancel_download') {
        const model = muscriptor.models.find((item) => item.model === args?.model);
        if (model) {
          model.downloading = false;
          model.progress = 0;
        }
        return null;
      }
      if (command === 'management_audiveris_languages_status')
        return audiverisLanguages.map((item) => ({ ...item }));
      if (command === 'management_audiveris_language_set_enabled') {
        const language = audiverisLanguages.find((item) => item.language === args?.language);
        if (language) {
          language.enabled = Boolean(args?.enabled);
          language.downloading = Boolean(args?.enabled);
          language.progress = args?.enabled ? 40 : 0;
        }
        return null;
      }
      if (command === 'management_audiveris_install_status') return { ...audiveris };
      if (command === 'management_audiveris_set_enabled') {
        preferences.audiverisEnabled = Boolean(args?.enabled);
        audiveris.downloading = Boolean(args?.enabled);
        audiveris.progress = args?.enabled ? 25 : 0;
        if (!args?.enabled) {
          for (const language of audiverisLanguages) {
            if (language.downloading) {
              language.enabled = false;
              language.downloading = false;
              language.progress = 0;
            }
          }
        }
        return null;
      }
      return undefined;
    },
  };
}
