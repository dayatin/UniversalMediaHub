class ApiException implements Exception {
  final int statusCode;
  final String errorCode;
  final String message;
  final dynamic details;

  const ApiException({
    required this.statusCode,
    required this.errorCode,
    required this.message,
    this.details,
  });

  @override
  String toString() => 'ApiException(status: $statusCode, code: $errorCode, message: $message)';
}
