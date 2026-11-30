import 'dart:async';
import '../models/auth.dart';
import '../providers/auth_provider.dart';

class ProfileSwitchState {
  final Profile? targetProfile;
  final bool isPromptingPin;
  final bool isLoading;
  final String? errorMessage;

  const ProfileSwitchState({
    this.targetProfile,
    this.isPromptingPin = false,
    this.isLoading = false,
    this.errorMessage,
  });

  ProfileSwitchState copyWith({
    Profile? targetProfile,
    bool? isPromptingPin,
    bool? isLoading,
    String? errorMessage,
    bool clearTarget = false,
    bool clearError = false,
  }) {
    return ProfileSwitchState(
      targetProfile: clearTarget ? null : (targetProfile ?? this.targetProfile),
      isPromptingPin: isPromptingPin ?? this.isPromptingPin,
      isLoading: isLoading ?? this.isLoading,
      errorMessage: clearError ? null : (errorMessage ?? this.errorMessage),
    );
  }
}

class ProfileSwitcherController {
  final AuthNotifier authNotifier;
  ProfileSwitchState _state = const ProfileSwitchState();
  final StreamController<ProfileSwitchState> _controller =
      StreamController<ProfileSwitchState>.broadcast();

  ProfileSwitcherController({required this.authNotifier});

  ProfileSwitchState get state => _state;
  Stream<ProfileSwitchState> get stateStream => _controller.stream;

  Future<bool> selectProfile(Profile profile) async {
    if (profile.hasPin) {
      _state = _state.copyWith(
        targetProfile: profile,
        isPromptingPin: true,
        clearError: true,
      );
      _emit();
      return false; // Awaiting PIN submission
    } else {
      _state = _state.copyWith(isLoading: true, clearError: true);
      _emit();

      final success = await authNotifier.switchProfile(profile.id);
      _state = _state.copyWith(
        isLoading: false,
        clearTarget: true,
        isPromptingPin: false,
        errorMessage: success ? null : 'Failed to switch profile',
      );
      _emit();
      return success;
    }
  }

  Future<bool> submitPin(String pin) async {
    final target = _state.targetProfile;
    if (target == null) {
      _state = _state.copyWith(errorMessage: 'No target profile selected');
      _emit();
      return false;
    }

    if (pin.length < 4 || pin.length > 6 || int.tryParse(pin) == null) {
      _state = _state.copyWith(errorMessage: 'PIN must be between 4 and 6 numeric digits');
      _emit();
      return false;
    }

    _state = _state.copyWith(isLoading: true, clearError: true);
    _emit();

    final success = await authNotifier.switchProfile(target.id, pin: pin);
    if (success) {
      _state = const ProfileSwitchState();
    } else {
      _state = _state.copyWith(
        isLoading: false,
        errorMessage: 'Incorrect PIN entered',
      );
    }
    _emit();
    return success;
  }

  void cancelPinPrompt() {
    _state = const ProfileSwitchState();
    _emit();
  }

  void _emit() {
    _controller.add(_state);
  }

  void dispose() {
    _controller.close();
  }
}
