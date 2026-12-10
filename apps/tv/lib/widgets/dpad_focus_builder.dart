import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:client_core/client_core.dart';
import '../theme/tv_theme.dart';

class DPadFocusBuilder extends StatefulWidget {
  final Widget Function(BuildContext context, bool isFocused) builder;
  final VoidCallback? onSelect;
  final bool autoFocus;
  final BorderRadius? borderRadius;

  const DPadFocusBuilder({
    super.key,
    required this.builder,
    this.onSelect,
    this.autoFocus = false,
    this.borderRadius,
  });

  @override
  State<DPadFocusBuilder> createState() => _DPadFocusBuilderState();
}

class _DPadFocusBuilderState extends State<DPadFocusBuilder> {
  bool _isFocused = false;

  @override
  Widget build(BuildContext context) {
    final radius = widget.borderRadius ?? BorderRadius.circular(12);
    final animDuration =
        UmhResponsive.animationDuration(context, const Duration(milliseconds: 180));
    final scrollDuration =
        UmhResponsive.animationDuration(context, const Duration(milliseconds: 250));

    return Semantics(
      button: true,
      focused: _isFocused,
      child: GestureDetector(
        onTap: widget.onSelect,
        child: Focus(
        autofocus: widget.autoFocus,
        onFocusChange: (focused) {
          setState(() {
            _isFocused = focused;
          });
          if (focused) {
            Scrollable.ensureVisible(
              context,
              alignment: 0.5,
              duration: scrollDuration,
              curve: Curves.easeInOut,
            );
          }
        },
        onKeyEvent: (node, event) {
          if (event is KeyDownEvent) {
            final key = event.logicalKey;
            if (key == LogicalKeyboardKey.select ||
                key == LogicalKeyboardKey.enter ||
                key == LogicalKeyboardKey.space ||
                key == LogicalKeyboardKey.gameButtonA) {
              widget.onSelect?.call();
              return KeyEventResult.handled;
            }
          }
          return KeyEventResult.ignored;
        },
        child: AnimatedScale(
          scale: _isFocused ? 1.05 : 1.0,
          duration: animDuration,
          curve: Curves.easeOutCubic,
          child: AnimatedContainer(
            duration: animDuration,
            decoration: BoxDecoration(
              borderRadius: radius,
              border: Border.all(
                color: _isFocused ? TvTheme.accent : Colors.transparent,
                width: 2.5,
              ),
              boxShadow: _isFocused
                  ? [
                      BoxShadow(
                        color: TvTheme.accent.withAlpha(90),
                        blurRadius: 16,
                        spreadRadius: 2,
                      ),
                    ]
                  : [],
            ),
            child: widget.builder(context, _isFocused),
          ),
        ),
      ),
      ),
    );
  }
}
