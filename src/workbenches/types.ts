export type RunTask = (task: () => Promise<void>) => Promise<void>;
export type Notify = (message: string) => void;

export type Anomaly = {
  id: string;
  issueNumber: string;
  title: string;
  category: string;
  status: string;
  description: string;
  occurrenceDate: string;
  assignedTo: string;
  resolution: string;
  reviewNote: string;
  createdAt: string;
  updatedAt: string;
  closedAt: string | null;
};

export type AnomalyUpdate = {
  title: string;
  category: string;
  description: string;
  occurrenceDate: string;
  assignedTo: string;
  resolution: string;
  reviewNote: string;
};

export type AnomalyEvidence = {
  id: string;
  anomalyId: string;
  targetType: string;
  targetId: string;
  relationType: string;
  createdAt: string;
  sourceVersion: string;
  sourceSha256: string;
  sourceSnapshotJson: string;
};

export type AnomalyHistory = {
  id: string;
  anomalyId: string;
  fromStatus: string;
  toStatus: string;
  actor: string;
  note: string;
  changedAt: string;
};

export type AnomalyDashboard = {
  total: number;
  evidenceCount: number;
  statusCounts: Array<{ status: string; count: number }>;
};

export type SqlScript = { id: string; title: string; currentVersionId: string | null };
export type SqlVersion = { id: string; versionNo: number; changeNote: string; content: string };
export type SqlDiff = {
  identical: boolean;
  addedLines: number;
  removedLines: number;
  preview: string[];
  previewTruncated: boolean;
};
export type SqlVersionRecord = {
  id: string;
  scriptId: string;
  versionNo: number;
  content: string;
  contentSha256: string;
  changeNote: string;
  createdAt: string;
};

export type DeliverableTemplate = {
  id: string;
  name: string;
  outputFormat: string;
  versionNo: number;
};

export type DeliverableDraft = {
  id: string;
  templateId: string;
  templateVersion: number;
  title: string;
  status: string;
  bodyMarkdown: string;
  createdAt: string;
  updatedAt: string;
  reviewedAt: string | null;
  confirmedAt: string | null;
};

export type DeliverableSource = {
  id: string;
  draftId: string;
  sourceType: string;
  sourceId: string;
  sourceVersion: string;
  sourceSha256: string;
  fieldPath: string;
  snapshotJson: string;
  createdAt: string;
};

export type DeliverableStatusEvent = {
  id: string;
  draftId: string;
  fromStatus: string;
  toStatus: string;
  actor: string;
  note: string;
  changedAt: string;
};
