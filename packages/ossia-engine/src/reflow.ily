% On the second pass allow ordinary bar breaks through sustained events
% only inside systems that ran out of room. Keep explicit break directives,
% beam constraints and the original music in both passes.
#(define (ossia-duration-guard context)
   (let ((until ZERO-MOMENT)
         (score (ly:context-find context 'Score)))
     (define (extend event)
       (let* ((now (ly:context-current-moment context))
              (end (ly:moment-add now (ly:event-length event now))))
         (when (ly:moment<? until end) (set! until end))))
     (make-engraver
       (listeners
         ((note-event engraver event) (extend event))
         ((rest-event engraver event) (extend event)))
       ((start-translation-timestep engraver)
        (let* ((now (ly:context-current-moment context))
               (time (ly:moment-main now)))
          (when (and (ly:moment<? now until)
                     (not (any (lambda (range) (<= (car range) time (cdr range)))
                               ossia-overfull)))
            (ly:context-set-property! score 'forbidBreak #t)))))))
\layout {
  \context {
    \Voice
    \remove Forbid_line_break_engraver
    \consists #ossia-duration-guard
  }
}
