{{/*
Shared PodSpec for umh-host across StatefulSet (sqlite/litestream) and Deployment (postgres HA).
*/}}
{{- define "umh.host.podSpec" -}}
serviceAccountName: {{ include "umh.serviceAccountName" . }}
{{- with .Values.imagePullSecrets }}
imagePullSecrets:
  {{- toYaml . | nindent 2 }}
{{- end }}
securityContext:
  {{- toYaml .Values.host.podSecurityContext | nindent 2 }}
  {{- if .Values.host.gpu.enabled }}
  supplementalGroups:
    {{- toYaml .Values.host.gpu.supplementalGroups | nindent 4 }}
  {{- end }}
initContainers:
{{- if eq .Values.database.mode "litestream" }}
  - name: litestream-restore
    image: "{{ .Values.database.litestream.image.repository }}:{{ .Values.database.litestream.image.tag }}"
    imagePullPolicy: {{ .Values.database.litestream.image.pullPolicy }}
    args:
      - restore
      - -if-db-not-exists
      - -if-replica-exists
      - -config
      - /etc/litestream/litestream.yml
      - {{ .Values.host.env.UMH_DATA_DIR }}/umh.db
    envFrom:
      - secretRef:
          name: {{ include "umh.litestreamSecretName" . }}
    volumeMounts:
      - name: data
        mountPath: {{ .Values.host.env.UMH_DATA_DIR }}
      - name: litestream-config
        mountPath: /etc/litestream
        readOnly: true
    securityContext:
      allowPrivilegeEscalation: false
      readOnlyRootFilesystem: true
      runAsNonRoot: true
      runAsUser: 10001
      capabilities:
        drop: ["ALL"]
{{- end }}
  - name: migrate-preflight
    image: {{ include "umh.host.image" . }}
    imagePullPolicy: {{ .Values.host.image.pullPolicy }}
    command: ["/usr/local/bin/umh-host", "--migrate-check"]
    envFrom:
      - configMapRef:
          name: {{ include "umh.fullname" . }}-config
      {{- if .Values.host.existingSecret }}
      - secretRef:
          name: {{ .Values.host.existingSecret }}
      {{- end }}
    {{- if eq .Values.database.mode "postgres" }}
    env:
      - name: UMH_DATABASE_URL
        valueFrom:
          secretKeyRef:
            name: {{ include "umh.postgresSecretName" . }}
            key: {{ .Values.database.postgres.existingSecretKey }}
    {{- end }}
    volumeMounts:
      - name: data
        mountPath: {{ .Values.host.env.UMH_DATA_DIR }}
      - name: cache
        mountPath: {{ .Values.host.env.UMH_CACHE_DIR }}
      - name: tmp
        mountPath: /tmp
    securityContext:
      {{- toYaml .Values.host.containerSecurityContext | nindent 6 }}
containers:
  - name: umh-host
    image: {{ include "umh.host.image" . }}
    imagePullPolicy: {{ .Values.host.image.pullPolicy }}
    ports:
      - name: http
        containerPort: {{ .Values.host.service.httpPort }}
        protocol: TCP
      - name: https
        containerPort: {{ .Values.host.service.httpsPort }}
        protocol: TCP
    envFrom:
      - configMapRef:
          name: {{ include "umh.fullname" . }}-config
      {{- if .Values.host.existingSecret }}
      - secretRef:
          name: {{ .Values.host.existingSecret }}
      {{- end }}
    {{- if eq .Values.database.mode "postgres" }}
    env:
      - name: UMH_DATABASE_URL
        valueFrom:
          secretKeyRef:
            name: {{ include "umh.postgresSecretName" . }}
            key: {{ .Values.database.postgres.existingSecretKey }}
      - name: UMH_DATABASE_MAX_CONNECTIONS
        value: {{ .Values.database.postgres.maxConnections | quote }}
    {{- end }}
    livenessProbe:
      {{- toYaml .Values.host.livenessProbe | nindent 6 }}
    readinessProbe:
      {{- toYaml .Values.host.readinessProbe | nindent 6 }}
    startupProbe:
      {{- toYaml .Values.host.startupProbe | nindent 6 }}
    resources:
      {{- toYaml .Values.host.resources | nindent 6 }}
    volumeMounts:
      - name: data
        mountPath: {{ .Values.host.env.UMH_DATA_DIR }}
      - name: media
        mountPath: {{ .Values.host.env.UMH_STORAGE_DIR }}
      - name: cache
        mountPath: {{ .Values.host.env.UMH_CACHE_DIR }}
      - name: tmp
        mountPath: /tmp
      {{- if .Values.host.gpu.enabled }}
      - name: dri-device
        mountPath: {{ .Values.host.gpu.devicePath }}
      {{- end }}
    securityContext:
      {{- toYaml .Values.host.containerSecurityContext | nindent 6 }}
      {{- if .Values.host.gpu.enabled }}
      privileged: false
      {{- end }}
{{- if eq .Values.database.mode "litestream" }}
  - name: litestream
    image: "{{ .Values.database.litestream.image.repository }}:{{ .Values.database.litestream.image.tag }}"
    imagePullPolicy: {{ .Values.database.litestream.image.pullPolicy }}
    args:
      - replicate
      - -config
      - /etc/litestream/litestream.yml
    envFrom:
      - secretRef:
          name: {{ include "umh.litestreamSecretName" . }}
    resources:
      {{- toYaml .Values.database.litestream.resources | nindent 6 }}
    volumeMounts:
      - name: data
        mountPath: {{ .Values.host.env.UMH_DATA_DIR }}
      - name: litestream-config
        mountPath: /etc/litestream
        readOnly: true
    securityContext:
      allowPrivilegeEscalation: false
      readOnlyRootFilesystem: true
      runAsNonRoot: true
      runAsUser: 10001
      capabilities:
        drop: ["ALL"]
{{- end }}
volumes:
  - name: data
    {{- if and .Values.storage.data.enabled (ne .Values.database.mode "postgres") }}
    persistentVolumeClaim:
      claimName: {{ include "umh.dataPvcName" . }}
    {{- else }}
    emptyDir: {}
    {{- end }}
  - name: media
    {{- if .Values.storage.media.enabled }}
    persistentVolumeClaim:
      claimName: {{ include "umh.mediaPvcName" . }}
    {{- else }}
    emptyDir: {}
    {{- end }}
  - name: cache
    emptyDir:
      {{- if .Values.storage.cache.medium }}
      medium: {{ .Values.storage.cache.medium | quote }}
      {{- end }}
      sizeLimit: {{ .Values.storage.cache.sizeLimit }}
  - name: tmp
    emptyDir:
      medium: Memory
      sizeLimit: {{ .Values.storage.tmp.sizeLimit | default "128Mi" }}
  {{- if eq .Values.database.mode "litestream" }}
  - name: litestream-config
    configMap:
      name: {{ include "umh.fullname" . }}-config
      items:
        - key: litestream.yml
          path: litestream.yml
  {{- end }}
  {{- if .Values.host.gpu.enabled }}
  - name: dri-device
    hostPath:
      path: {{ .Values.host.gpu.devicePath }}
      type: Directory
  {{- end }}
{{- with .Values.host.nodeSelector }}
nodeSelector:
  {{- toYaml . | nindent 2 }}
{{- end }}
{{- with .Values.host.tolerations }}
tolerations:
  {{- toYaml . | nindent 2 }}
{{- end }}
{{- with .Values.host.affinity }}
affinity:
  {{- toYaml . | nindent 2 }}
{{- end }}
{{- end }}
