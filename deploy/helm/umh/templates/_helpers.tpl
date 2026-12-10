{{/*
Expand the name of the chart.
*/}}
{{- define "umh.name" -}}
{{- default .Chart.Name .Values.nameOverride | trunc 63 | trimSuffix "-" }}
{{- end }}

{{/*
Create a default fully qualified app name.
*/}}
{{- define "umh.fullname" -}}
{{- if .Values.fullnameOverride }}
{{- .Values.fullnameOverride | trunc 63 | trimSuffix "-" }}
{{- else }}
{{- $name := default .Chart.Name .Values.nameOverride }}
{{- if contains $name .Release.Name }}
{{- .Release.Name | trunc 63 | trimSuffix "-" }}
{{- else }}
{{- printf "%s-%s" .Release.Name $name | trunc 63 | trimSuffix "-" }}
{{- end }}
{{- end }}
{{- end }}

{{/*
Create chart name and version as used by the chart label.
*/}}
{{- define "umh.chart" -}}
{{- printf "%s-%s" .Chart.Name .Chart.Version | replace "+" "_" | trunc 63 | trimSuffix "-" }}
{{- end }}

{{/*
Common labels
*/}}
{{- define "umh.labels" -}}
helm.sh/chart: {{ include "umh.chart" . }}
{{ include "umh.selectorLabels" . }}
{{- if .Chart.AppVersion }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
{{- end }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
{{- end }}

{{/*
Selector labels
*/}}
{{- define "umh.selectorLabels" -}}
app.kubernetes.io/name: {{ include "umh.name" . }}
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end }}

{{/*
Host component labels & selectors
*/}}
{{- define "umh.host.labels" -}}
{{ include "umh.labels" . }}
app.kubernetes.io/component: host
{{- end }}

{{- define "umh.host.selectorLabels" -}}
{{ include "umh.selectorLabels" . }}
app.kubernetes.io/component: host
{{- end }}

{{/*
Relay component labels & selectors
*/}}
{{- define "umh.relay.labels" -}}
{{ include "umh.labels" . }}
app.kubernetes.io/component: relay
{{- end }}

{{- define "umh.relay.selectorLabels" -}}
{{ include "umh.selectorLabels" . }}
app.kubernetes.io/component: relay
{{- end }}

{{/*
ServiceAccount name
*/}}
{{- define "umh.serviceAccountName" -}}
{{- if .Values.serviceAccount.create }}
{{- default (include "umh.fullname" .) .Values.serviceAccount.name }}
{{- else }}
{{- default "default" .Values.serviceAccount.name }}
{{- end }}
{{- end }}

{{/*
Host container image
*/}}
{{- define "umh.host.image" -}}
{{- printf "%s:%s" .Values.host.image.repository (default .Chart.AppVersion .Values.host.image.tag) }}
{{- end }}

{{/*
Relay container image
*/}}
{{- define "umh.relay.image" -}}
{{- printf "%s:%s" .Values.relay.image.repository (default .Chart.AppVersion .Values.relay.image.tag) }}
{{- end }}

{{/*
Data PVC name
*/}}
{{- define "umh.dataPvcName" -}}
{{- if .Values.storage.data.existingClaim }}
{{- .Values.storage.data.existingClaim }}
{{- else }}
{{- printf "%s-data" (include "umh.fullname" .) }}
{{- end }}
{{- end }}

{{/*
Media PVC name
*/}}
{{- define "umh.mediaPvcName" -}}
{{- if .Values.storage.media.existingClaim }}
{{- .Values.storage.media.existingClaim }}
{{- else }}
{{- printf "%s-media" (include "umh.fullname" .) }}
{{- end }}
{{- end }}

{{/*
Litestream S3 credentials secret name
*/}}
{{- define "umh.litestreamSecretName" -}}
{{- if .Values.database.litestream.existingSecret }}
{{- .Values.database.litestream.existingSecret }}
{{- else }}
{{- printf "%s-db-secrets" (include "umh.fullname" .) }}
{{- end }}
{{- end }}

{{/*
PostgreSQL DSN secret name
*/}}
{{- define "umh.postgresSecretName" -}}
{{- if .Values.database.postgres.existingSecret }}
{{- .Values.database.postgres.existingSecret }}
{{- else }}
{{- printf "%s-db-secrets" (include "umh.fullname" .) }}
{{- end }}
{{- end }}
