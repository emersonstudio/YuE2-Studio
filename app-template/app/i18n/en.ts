export const en = {
  appName: 'Studio Template',
  appTagline: 'Native Desktop Workspace',
  portableEdition: 'Portable',

  // Navigation
  navWorkspace: 'Workspace',
  navJournal: 'Journal',
  collapseSidebar: 'Collapse sidebar',
  expandSidebar: 'Expand sidebar',
  lightMode: 'Light mode',
  darkMode: 'Dark mode',
  settings: 'Settings',

  // Status & resources
  serviceReady: 'Local service ready',
  serviceConnecting: 'Connecting to service',
  serviceUnavailable: 'Service unavailable',
  databaseReady: 'SQLite ready',
  databaseOffline: 'SQLite offline',
  systemResources: 'System resources',
  studioProcess: 'Studio process',
  popOutMonitor: 'Pop out resource monitor',
  dockMonitor: 'Dock resource monitor',

  // Offline screen
  offlineTitle: 'Local service is offline',
  offlineBody: 'The embedded Rust/Axum service is not responding on loopback. Start the service or retry the connection.',
  offlineRetrying: 'Retrying automatically',
  offlineElapsed: '{seconds}s elapsed',
  offlineRestartDesktop: 'Restart local service',
  offlineRetry: 'Retry connection',

  // Workspace view
  workspaceTitle: 'Workspace Items',
  workspaceSubtitle: 'SQLite-backed CRUD workspace with live Axum API and Server-Sent Events.',
  newItem: 'New item',
  searchPlaceholder: 'Search items by title, summary, or tag...',
  filterAll: 'All',
  filterDraft: 'Draft',
  filterActive: 'Active',
  filterArchived: 'Archived',
  emptyItemsTitle: 'No workspace items yet',
  emptyItemsBody: 'Create your first item to test the local SQLite database and live journal.',
  itemTitleLabel: 'Title',
  itemTitlePlaceholder: 'e.g. Architecture specification',
  itemSummaryLabel: 'Summary',
  itemSummaryPlaceholder: 'Short description or notes...',
  itemStatusLabel: 'Status',
  itemTagsLabel: 'Tags (comma-separated)',
  itemTagsPlaceholder: 'rust, tauri, ui',
  createAction: 'Create item',
  saveChanges: 'Save changes',
  deleteItem: 'Delete item',
  deleteConfirmTitle: 'Delete this item?',
  deleteConfirmMessage: 'This permanently removes the selected item from the local SQLite database.',
  selectItemPrompt: 'Select an item to inspect or edit its details.',
  itemCreated: 'Workspace item created.',
  itemUpdated: 'Workspace item saved.',
  itemDeleted: 'Workspace item deleted.',

  // Background jobs
  jobsTitle: 'Background Jobs',
  startSampleJob: 'Run sample job',
  cancelJob: 'Cancel job',
  noJobsYet: 'No background jobs started yet.',
  jobStarted: 'Background job started.',
  jobCancelled: 'Background job cancelled.',

  // Journal view
  journalTitle: 'Activity Journal',
  journalSubtitle: 'Bounded audit log stored in SQLite and updated via live events.',
  journalEmpty: 'No journal entries recorded yet.',
  journalNotePlaceholder: 'Add a manual note to the journal...',
  journalAddAction: 'Log note',
  journalAdded: 'Journal entry added.',

  // Settings modal
  settingsTitle: 'Studio Settings',
  settingsGeneralTab: 'General',
  settingsProvidersTab: 'Providers',
  settingsRuntimeTab: 'Runtime',
  displayNameLabel: 'Display name',
  displayNameHint: 'Shown in the sidebar footer and local profile.',
  languageLabel: 'Interface language',
  themeLabel: 'Appearance',
  telemetryLabel: 'Anonymous diagnostics',
  telemetryHint: 'Disabled by default in local-first studio applications.',
  providersNotice: 'Capability-level routing lets each feature run locally or through a remote provider configured in config/provider-profiles.json.',
  executionModeLocal: 'Local engine',
  executionModeRemote: 'Remote provider',
  runtimeDataDir: 'Data directory',
  runtimeVersion: 'Service version',
  runtimeMode: 'Execution mode',
  settingsSaved: 'Settings saved to SQLite.',

  // Generic actions
  cancel: 'Cancel',
  close: 'Close',
  delete: 'Delete',
  save: 'Save',
  technicalDetails: 'Technical details',
  closeNotification: 'Dismiss notification',
} as const;

export type TranslationKey = keyof typeof en;
export type TranslationDict = Record<TranslationKey, string>;
