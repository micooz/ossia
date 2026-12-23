% The scratch event stream is JSON Lines. Positions and lengths are exact whole-note fractions.
#(define ossia-xml-port (open-output-file "notation.jsonl"))
#(define ossia-xml-contexts (make-hash-table))
#(define ossia-xml-next-id 0)
#(define ossia-xml-books 0)
#(define ossia-xml-auto-staccatos (make-hash-table))

#(define (ossia-xml-json value)
   (let ((out ossia-xml-port))
     (cond
      ((boolean? value) (display (if value "true" "false") out))
      ((integer? value) (display value out))
      ((symbol? value) (ossia-xml-json (symbol->string value)))
      ((string? value)
       (write-char #\" out)
       (string-for-each
        (lambda (c)
          (cond
           ((char=? c #\") (display "\\\"" out))
           ((char=? c #\\) (display "\\\\" out))
           ((< (char->integer c) 32) (format out "\\u~4,'0x" (char->integer c)))
           (else (write-char c out))))
        value)
       (write-char #\" out))
      ((list? value)
       (display "[" out)
       (unless (null? value)
         (ossia-xml-json (car value))
         (for-each (lambda (item) (display "," out) (ossia-xml-json item)) (cdr value)))
       (display "]" out))
      (else (ly:error "unsupported Ossia MusicXML event value")))))

#(define (ossia-xml-line . fields)
   (ossia-xml-json fields)
   (newline ossia-xml-port))

#(define (ossia-xml-text value)
   (cond ((string? value) value)
         ((and (markup? value) (not (null? value))) (markup->string value))
         (else "")))

#(define (ossia-xml-direction ctx event grob)
   (let ((explicit (and (ly:stream-event? event) (ly:event-property event 'direction 0)))
         (tweak (and (eq? grob 'Script) (ly:stream-event? event)
                     (let ((tweaks (ly:event-property event 'tweaks '())))
                       (or (assoc-get 'direction tweaks #f)
                           (assoc-ref tweaks '(Script . direction)))))))
     (cond
       ((memv tweak '(1 -1)) tweak)
       ((eq? tweak ly:script-interface::calc-direction) 0)
       ((memv explicit '(1 -1)) explicit)
       ((and (eq? grob 'Script) (ly:stream-event? event)
             (eq? (ly:event-property event 'articulation-type) 'staccato)
             (hash-ref ossia-xml-auto-staccatos (ossia-xml-origin event #t))) 0)
       (else
         (let ((setting (assoc-get 'direction (ly:context-grob-definition ctx grob) 0)))
           (if (memv setting '(1 -1)) setting 0))))))

#(define (ossia-xml-context ctx)
   (if (or (not (ly:context? ctx)) (eq? (ly:context-name ctx) 'Global))
       0
       (or (hashq-ref ossia-xml-contexts ctx)
           (let* ((parent (ossia-xml-context (ly:context-parent ctx)))
                  (id (+ ossia-xml-next-id 1)))
             (set! ossia-xml-next-id id)
             (hashq-set! ossia-xml-contexts ctx id)
             (ossia-xml-line 'context id parent (ly:context-name ctx) (ly:context-id ctx))
             id))))

#(define* (ossia-xml-origin event #:optional (scalar-offset? #f))
   (let ((origin (cond ((ly:stream-event? event) (ly:event-property event 'origin #f))
                       ((ly:music? event) (ly:music-property event 'origin #f))
                       (else #f))))
     (if (ly:input-location? origin)
         (let ((loc (ly:input-file-line-char-column origin)))
           (if (string=? (basename (car loc)) "score.ly")
               (list (cadr loc) (if scalar-offset? (caddr loc) (cadddr loc))) '()))
         '())))

#(define (ossia-xml-fraction n) (list (numerator n) (denominator n)))
#(define (ossia-xml-time ctx) (ly:moment-main (ly:context-current-moment ctx)))
#(define (ossia-xml-moment ctx)
   (let ((moment (ly:context-current-moment ctx)))
     (list (ossia-xml-fraction (ly:moment-main moment))
           (ossia-xml-fraction (ly:moment-grace moment)))))
#(define (ossia-xml-emit kind ctx event . fields)
   (ossia-xml-line kind (ossia-xml-context ctx) (ossia-xml-moment ctx)
                   (ossia-xml-origin event) fields))

#(define (ossia-xml-pitch p)
   (list (ly:pitch-notename p) (+ 4 (ly:pitch-octave p))
         (ossia-xml-fraction (* 2 (ly:pitch-alteration p)))))

#(define (ossia-xml-duration e)
   (let ((d (ly:event-property e 'duration)))
     (list (ossia-xml-fraction (ly:moment-main (ly:duration->moment d)))
           (ly:duration-log d) (ly:duration-dot-count d))))

#(define (ossia-xml-unsupported ctx e description)
   (ossia-xml-emit 'unsupported ctx e description))

#(define (ossia-xml-sound event)
   (and (ly:stream-event? event)
        (let ((pitch (ly:event-property event 'pitch #f)))
          (if (ly:pitch? pitch) (ossia-xml-pitch pitch)
              (ly:event-property event 'drum-type #f)))))

% Preserve the resolved notation and playback key independently. A custom
% drum table can put several instruments on the same line.
#(define (ossia-xml-drum-style ctx event sound)
   (let* ((table (ly:context-property ctx 'drumStyleTable))
          (spec (and (hash-table? table) (hashq-ref table sound)))
          (pitches (ly:context-property ctx 'drumPitchTable #f))
          (pitch (if (hash-table? pitches) (hashq-ref pitches sound)
                     (assq-ref midiDrumPitches sound))))
     (cond
      ((eq? table drums-style) '())
      ((and (list? spec) (= 3 (length spec)) (integer? (caddr spec))
            (or (symbol? (car spec)) (null? (car spec)))
            (or (not (cadr spec)) (symbol? (cadr spec))
                (and (pair? (cadr spec)) (symbol? (caadr spec)) (integer? (cdadr spec)))))
       (let ((sign (cadr spec)))
         (list (list (if (null? (car spec)) 'default (car spec))
                     (caddr spec)
                     (if (pair? sign) (car sign) (or sign ""))
                     (if (pair? sign) (cdr sign) 1)
                     (if (ly:pitch? pitch) (+ 60 (ly:pitch-semitones pitch)) -1)))))
      (else (ossia-xml-unsupported ctx event "an invalid drum style entry") '()))))

#(define (ossia-xml-digit ctx event)
   (let ((digit (or (ly:event-property event 'digit #f)
                    (string->number (ossia-xml-text (ly:event-property event 'text ""))))))
     (if (and (and (integer? digit) (exact? digit)) (<= 0 digit 255))
         digit
         (begin (ossia-xml-unsupported ctx event "a non-numeric fingering") 0))))

#(define (ossia-xml-note e event)
   (let* ((ctx (ly:translator-context e))
          (sound (ossia-xml-sound event))
          (drums? (eq? (ly:context-name ctx) 'DrumVoice)))
     (cond
      ((not sound) (ossia-xml-unsupported ctx event "unpitched note"))
      ((not (eq? drums? (symbol? sound)))
       (ossia-xml-unsupported ctx event "a note in the wrong drum or pitched voice"))
      (else
         (when (ly:event-property event 'ossia-xml-after-grace #f)
           (ossia-xml-emit 'after-grace ctx event))
         (apply ossia-xml-emit 'note ctx event sound (ossia-xml-duration event)
          (and (not (zero? (ly:moment-grace (ly:context-current-moment ctx))))
               (equal? (assoc-get 'stroke-style (ly:context-grob-definition ctx 'Flag)) "grace"))
          (ly:event-property event 'force-accidental #f)
          (ly:event-property event 'cautionary #f)
          (map (lambda (art)
                 (let* ((class (car (ly:event-property art 'class)))
                        (grob (cond ((eq? class 'phrasing-slur-event) 'PhrasingSlur)
                                    ((eq? class 'slur-event) 'Slur)
                                    (else 'Script))))
                   (list class
                         (ly:event-property art 'span-direction 0)
                         (if (ly:in-event-class? art 'fingering-event)
                             (number->string (ossia-xml-digit ctx art))
                             (ly:event-property art 'articulation-type ""))
                         (format #f "~a" (ly:event-property art 'spanner-id ""))
                         (ossia-xml-direction ctx art grob))))
               (filter ly:stream-event? (ly:event-property event 'articulations '())))
          (and drums? (eq? #t (assoc-get 'parenthesized (ly:event-property event 'tweaks '()))))
          (if drums? (ossia-xml-drum-style ctx event sound) '()))))))

#(define ((ossia-xml-rest kind) e event)
   (let ((ctx (ly:translator-context e)))
     (if (= 0 (ly:moment-grace-numerator (ly:context-current-moment ctx)))
         (ossia-xml-emit kind ctx event (ossia-xml-duration event))
         (ossia-xml-unsupported ctx event "grace rest"))))

#(define (ossia-xml-span e event)
   (let ((ctx (ly:translator-context e)))
     (ossia-xml-emit (car (ly:event-property event 'class)) ctx event
                     (ly:event-property event 'span-direction 0))))

#(define (ossia-xml-slur e event)
   (let* ((ctx (ly:translator-context e))
          (class (car (ly:event-property event 'class)))
          (grob (if (eq? class 'phrasing-slur-event) 'PhrasingSlur 'Slur)))
     (ossia-xml-emit class ctx event
                     (ly:event-property event 'span-direction 0)
                     (format #f "~a" (ly:event-property event 'spanner-id ""))
                     (ossia-xml-direction ctx event grob))))

#(define (ossia-xml-tuplet e event)
   (let ((ctx (ly:translator-context e)))
     (if (= START (ly:event-property event 'span-direction))
         (ossia-xml-emit 'tuplet ctx event
                         (ly:event-property event 'numerator)
                         (ly:event-property event 'denominator)
                         (ossia-xml-fraction (ly:moment-main (ly:event-property event 'length)))
                         (ossia-xml-direction ctx event 'TupletBracket))
         (ossia-xml-emit 'tuplet-end ctx event))))

#(define (ossia-xml-dynamic e event)
   (let* ((ctx (ly:translator-context e))
          (stencil (assoc-get 'stencil (ly:context-grob-definition ctx 'DynamicText) #t))
          (tweak (assoc-get 'stencil (ly:event-property event 'tweaks '()) #t))
          (visible (and (not (eq? #f stencil)) (not (eq? #f tweak)))))
     (ossia-xml-emit 'dynamic ctx event
                     (ossia-xml-text (ly:event-property event 'text))
                     visible)))

#(define ((ossia-xml-reject what) e event)
   (ossia-xml-unsupported (ly:translator-context e) event what))

#(define ossia-xml-stems (make-hash-table))
#(define ossia-xml-beams '())
#(define ossia-xml-tie-heads (make-hash-table))
#(define ossia-xml-ties '())

#(define ossia-xml-glissandi '())
#(define ossia-xml-tuplet-brackets '())

% LilyPond resolves glissandoMap, skipped heads and chord endpoints.
% Reuse a number only after its previous spanner has ended.
#(define (ossia-xml-write-glissandi)
   (let ((ends (make-vector 16 #f)))
     (for-each
      (lambda (line)
        (let* ((left (ly:spanner-bound line LEFT))
               (right (ly:spanner-bound line RIGHT))
               (head (hashq-ref ossia-xml-tie-heads left))
               (next (hashq-ref ossia-xml-tie-heads right)))
          (when (and head next (= (car head) (car next)))
            (let* ((slot (find (lambda (i)
                                 (let ((end (vector-ref ends i)))
                                   (or (not end) (not (ly:moment<? (caddr head) end)))))
                               (iota 16)))
                   (start (ly:grob-property left 'cause))
                   (stop (ly:grob-property right 'cause)))
              (if slot
                  (begin
                    (vector-set! ends slot (caddr next))
                    (ossia-xml-line 'gliss-start (car head) (cadr head) (ossia-xml-origin start)
                                    (list (ossia-xml-sound start) (+ 1 slot)))
                    (ossia-xml-line 'gliss-stop (car next) (cadr next) (ossia-xml-origin stop)
                                    (list (ossia-xml-sound stop) (+ 1 slot))))
                  (ossia-xml-line 'reject "More than sixteen concurrent glissandi"))))))
      (reverse ossia-xml-glissandi))))

#(define (ossia-xml-write-ties)
   (for-each
    (lambda (tie)
      (let* ((left (ly:spanner-bound tie LEFT))
             (right (ly:spanner-bound tie RIGHT))
             (head (hashq-ref ossia-xml-tie-heads left))
             (next (hashq-ref ossia-xml-tie-heads right)))
        (when (and head next (= (car head) (car next)))
          (let* ((cause (ly:grob-property left 'cause))
                 (target (ly:grob-property right 'cause))
                 (sound (ossia-xml-sound cause))
                 (end-sound (ossia-xml-sound target)))
            (when (and sound end-sound)
              (ossia-xml-line 'tied-head (car head) (cadr head)
                              (ossia-xml-origin cause) (list sound))
              (ossia-xml-line 'tied-stop (car next) (cadr next)
                              (ossia-xml-origin target) (list end-sound)))))))
    ossia-xml-ties))

#(define (ossia-xml-stem-counts stem)
   (let ((beaming (ly:grob-property stem 'beaming)))
     (if (pair? beaming)
         (map (lambda (side) (if (list? side) (length side) 0))
              (list (car beaming) (cdr beaming)))
         '(0 0))))

#(define (ossia-xml-write-beams)
   ;; Automatic stem direction depends on the complete chord and beam.
   (hash-for-each
    (lambda (stem anchor)
      (when (eq? (caddr anchor) 'DrumVoice)
        (let ((direction (ly:grob-property stem 'direction 0)))
          (when (memv direction '(1 -1))
            (ossia-xml-line 'stem-direction (car anchor) (cadr anchor) '() (list direction))))))
    ossia-xml-stems)
   (for-each
    (lambda (beam)
      (let* ((array (ly:grob-object beam 'stems))
             (stems (if (ly:grob-array? array) (ly:grob-array->list array) '()))
             (anchors (map (lambda (stem) (hashq-ref ossia-xml-stems stem)) stems)))
        (when (and (pair? anchors) (every pair? anchors)
                   (every (lambda (anchor) (= (car anchor) (caar anchors))) anchors))
          ;; Each side stores one entry per beam level. Compare adjacent stems
          ;; to distinguish connected beams from partial beams (hooks).
          (let loop ((anchors anchors) (counts (map ossia-xml-stem-counts stems)) (prev-right 0))
            (unless (null? anchors)
              (let* ((anchor (car anchors))
                     (left (caar counts))
                     (right (cadar counts))
                     (next-left (if (pair? (cdr counts)) (caadr counts) 0))
                     (levels
                      (map (lambda (level)
                             (let ((before (<= level (min left prev-right)))
                                   (after (<= level (min right next-left))))
                               (cond ((and before after) "continue")
                                     (before "end")
                                     (after "begin")
                                     ((<= level right) "forward hook")
                                     (else "backward hook"))))
                           (iota (max left right) 1))))
                (unless (null? levels)
                  (ossia-xml-line 'beam (car anchor) (cadr anchor) '() (list levels)))
                (loop (cdr anchors) (cdr counts) right)))))))
    ossia-xml-beams))

#(define (ossia-xml-write-tuplet-brackets)
   (for-each
    (lambda (entry)
      (let* ((cid (car entry))
             (moment (cadr entry))
             (grob (caddr entry))
             (vis (ly:grob-property grob 'bracket-visibility))
             (st-data (ly:grob-property-data grob 'stencil))
             (cols (ly:grob-object grob 'note-columns))
             (n (if (ly:grob-array? cols) (ly:grob-array-length cols) 0))
             (beams (if (> n 0)
                        (map (lambda (i)
                               (let* ((col (ly:grob-array-ref cols i))
                                      (stem (ly:grob-object col 'stem)))
                                 (and (ly:grob? stem) (ly:grob-object stem 'beam))))
                             (iota n))
                        '()))
             (beam (and (pair? beams) (car beams)))
             (beam-stems (and (ly:grob? beam) (ly:grob-object beam 'stems)))
             (same-beam (and (ly:grob? beam)
                             (every (lambda (b) (eq? b beam)) beams)
                             (ly:grob-array? beam-stems)
                             (= (ly:grob-array-length beam-stems) n)))
             (shown (cond
                     ((or (eq? st-data #f) (eq? vis #f)) #f)
                     ((eq? vis #t) #t)
                     (else (not same-beam))))
             (cause (ly:grob-property grob 'cause))
             (len-mom (and (ly:stream-event? cause) (ly:event-property cause 'length #f)))
             (len-frac (and (ly:moment? len-mom) (ossia-xml-fraction (ly:moment-main len-mom)))))
        (ossia-xml-line 'tuplet-bracket cid moment '()
                        (if len-frac (list shown len-frac) (list shown)))))
    (reverse ossia-xml-tuplet-brackets)))

#(define (ossia-xml-voice ctx)
   (let ((staff 0) (anchor #f) (program #f))
    (make-engraver
    (listeners
     ((note-event e event)
      (set! anchor event)
      ;; Read the effective setting, including inheritance and staff changes.
      ;; An empty first value records a voice with no explicit instrument.
      (unless (eq? (ly:context-name ctx) 'DrumVoice)
        (let ((current (ly:context-property ctx 'midiInstrument "")))
          (unless (equal? current program)
            (set! program current)
            (ossia-xml-emit 'midi-instrument ctx event current))))
      (ossia-xml-note e event))
     ((rest-event e event)
      (set! anchor event)
      ((ossia-xml-rest 'rest) e event))
     ((multi-measure-rest-event e event)
      (set! anchor event)
      ((ossia-xml-rest 'measure-rest) e event))
     ((skip-event e event)
      (set! anchor event)
      ((ossia-xml-rest 'skip) e event))
     (tie-event . ossia-xml-span)
     (repeat-tie-event . ossia-xml-span)
     (laissez-vibrer-event . ossia-xml-span)
     ((arpeggio-event e event)
      (let ((direction (assoc-get 'arpeggio-direction (ly:context-grob-definition ctx 'Arpeggio) 0)))
        (ossia-xml-emit 'arpeggio ctx event (if (integer? direction) direction 0))))
     (slur-event . ossia-xml-slur)
     (phrasing-slur-event . ossia-xml-slur)
     ((articulation-event e event)
      (ossia-xml-emit 'articulation-event ctx event
                      (ly:event-property event 'articulation-type "")
                      (ossia-xml-direction ctx event 'Script)))
     ((multi-measure-articulation-event e event)
      (ossia-xml-emit 'articulation-event ctx event
                      (ly:event-property event 'articulation-type "")
                      (ossia-xml-direction ctx event 'Script)))
     ((text-script-event e event)
      (ossia-xml-emit 'words ctx event (ossia-xml-text (ly:event-property event 'text ""))
                      (ly:event-property event 'direction 0)))
     ((ottava-event e event)
      (ossia-xml-emit 'ottava (ly:context-find ctx 'Staff) event
                      (ly:event-property event 'ottava-number)))
     (trill-span-event . ossia-xml-span)
     (sostenuto-event . ossia-xml-span)
     (una-corda-event . ossia-xml-span)
     ((glissando-event e event) (ossia-xml-emit 'glissando ctx event))
     ((breathing-event e event) (ossia-xml-emit 'breath ctx event))
     ((fingering-event e event)
      (ossia-xml-emit 'fingering-event ctx event (ossia-xml-digit ctx event)))
     (tuplet-span-event . ossia-xml-tuplet)
     (sustain-event . ossia-xml-span)
     (absolute-dynamic-event . ossia-xml-dynamic)
     (crescendo-event . ossia-xml-span)
     (decrescendo-event . ossia-xml-span)
     ((percent-event e event) ((ossia-xml-reject "percent repeat") e event))
     ((double-percent-event e event) ((ossia-xml-reject "percent repeat") e event))
     ((tremolo-event e event)
      (ossia-xml-emit 'tremolo-event (ly:translator-context e) event
                       (ly:event-property event 'tremolo-type)))
     ((tremolo-span-event e event) ((ossia-xml-reject "alternating tremolo") e event)))
    (acknowledgers
     ((note-head-interface e head source)
      (hashq-set! ossia-xml-tie-heads head
                  (list (ossia-xml-context ctx) (ossia-xml-moment ctx) (ly:context-current-moment ctx))))
     ((rest-interface e rest source)
      (let ((position (ly:grob-property-data rest 'staff-position)))
        (when (integer? position)
          (ossia-xml-emit 'rest-position ctx #f position))))
     ((tuplet-bracket-interface e grob source)
      (set! ossia-xml-tuplet-brackets
            (cons (list (ossia-xml-context ctx) (ossia-xml-moment ctx) grob)
                  ossia-xml-tuplet-brackets)))
     ((glissando-interface e line source)
      (set! ossia-xml-glissandi (cons line ossia-xml-glissandi)))
     ((tie-interface e tie source)
      ;; RepeatTie and LaissezVibrerTie are single-note items. Only a
      ;; spanner has bounds that identify a pair of sounding notes.
      (when (ly:spanner? tie)
        (set! ossia-xml-ties (cons tie ossia-xml-ties))))
     ((stem-interface e stem source)
      ;; Read overrides before engraving resolves automatic directions.
      ;; Drum voices use the final direction from the beam pass.
      (unless (eq? (ly:context-name ctx) 'DrumVoice)
        (let ((direction (ly:grob-property-data stem 'direction)))
          (when (memv direction '(1 -1))
            (ossia-xml-emit 'stem-direction ctx #f direction))))
      (hashq-set! ossia-xml-stems stem
                  (list (ossia-xml-context ctx) (ossia-xml-moment ctx) (ly:context-name ctx)))))
    (end-acknowledgers
     ((beam-interface e beam source)
      (set! ossia-xml-beams (cons beam ossia-xml-beams))))
    ((initialize e)
     (ossia-xml-context ctx)
     (set! staff (ossia-xml-context (ly:context-find ctx 'Staff))))
    ((stop-translation-timestep e)
     ;; Reparenting changes the staff at this timestep but preserves the voice ID.
     (let ((current (ossia-xml-context (ly:context-find ctx 'Staff))))
       (unless (= staff current)
         (set! staff current)
         (ossia-xml-emit 'voice-staff ctx anchor current)))
     (set! anchor #f)))))

#(define (ossia-xml-lyric e event)
   (let* ((ctx (ly:translator-context e))
          (voice (ossia-xml-context (ly:context-property ctx 'associatedVoiceContext #f)))
          (kind (car (ly:event-property event 'class)))
          (raw (ly:event-property event 'text #f))
          (text (ossia-xml-text raw)))
     ;; Preserve explicit dynamic markup before flattening a timed Lyrics line.
     (if (and (zero? voice) (eq? kind 'lyric-event)
              (not (string-null? text))
              (let ((dynamic (make-dynamic-markup text)))
                (or (equal? raw dynamic)
                    (equal? raw (make-line-markup (list dynamic))))))
         (ossia-xml-emit 'dynamic ctx event text #t)
         (ossia-xml-emit kind ctx event voice text))))

#(define ossia-xml-lyrics
   (make-engraver
    (listeners
     (lyric-event . ossia-xml-lyric)
     (hyphen-event . ossia-xml-lyric)
     (extender-event . ossia-xml-lyric))
    ((initialize e) (ossia-xml-context (ly:translator-context e)))))

#(define (ossia-xml-chords ctx)
   (let ((notes '()) (no-chord #f))
     (make-engraver
      (listeners
       ((note-event e event) (set! notes (cons event notes)))
       ((rest-event e event) (set! no-chord event)))
      ((initialize e) (ossia-xml-context ctx))
      ((stop-translation-timestep e)
       (when (or (pair? notes) no-chord)
         (let* ((properties (ly:context-grob-definition ctx 'ChordName))
                (visible (not (eq? #f (assoc-get 'stencil properties)))))
           (if (pair? notes)
               (let ((pitches
                      (filter-map
                       (lambda (n)
                         (let ((p (ly:event-property n 'pitch))
                               (oct (ly:event-property n 'octavation #f)))
                           (and (not (ly:event-property n 'bass #f))
                                (if (integer? oct)
                                    (ly:pitch-transpose p (ly:make-pitch (- oct) 0))
                                    p))))
                       notes))
                     (bass (find (lambda (n) (or (ly:event-property n 'bass #f)
                                                 (ly:event-property n 'inversion #f))) notes)))
                 (ossia-xml-emit 'harmony ctx (car notes)
                                  (map ossia-xml-pitch (sort pitches ly:pitch<?))
                                  (if bass (list (ossia-xml-pitch (ly:event-property bass 'pitch))) '())
                                  visible))
               (ossia-xml-emit 'no-chord ctx no-chord visible))))
       (set! notes '())
       (set! no-chord #f)))))

#(define (ossia-xml-key e event)
   (let* ((ctx (ly:translator-context e))
          (tonic (ly:event-property event 'tonic #f))
          (entries (ly:event-property event 'pitch-alist '())))
     (if (and (ly:pitch? tonic) (every (lambda (entry) (integer? (car entry))) entries))
         (ossia-xml-emit 'key ctx event (ossia-xml-pitch tonic)
                          (map (lambda (entry) (list (car entry) (ossia-xml-fraction (* 2 (cdr entry))))) entries))
         (ossia-xml-unsupported ctx event "nonstandard key signature"))))

#(define (ossia-xml-staff ctx)
   (let ((clef #f) (name #f) (transposition #f))
     (make-engraver
      (listeners (key-change-event . ossia-xml-key))
      (acknowledgers
       ((time-signature-interface e grob source)
        (let* ((visible (not (eq? #f (ly:grob-property-data grob 'stencil))))
               (style (ly:grob-property grob 'style))
               (sig (ly:grob-property grob 'time-signature))
               (symbol (cond
                        ((not (memq style '(C default))) "")
                        ((equal? sig '(4 . 4)) "common")
                        ((equal? sig '(2 . 2)) "cut")
                        (else ""))))
          (ossia-xml-emit 'time-signature-visible ctx #f visible symbol))))
      ((initialize e)
       (ossia-xml-context ctx)
       (when (eq? (ly:context-name ctx) 'DrumStaff)
         (let ((lines (assoc-get 'line-count (ly:context-grob-definition ctx 'StaffSymbol) 5)))
           (if (and (integer? lines) (<= 1 lines 5))
               (ossia-xml-emit 'drum-lines ctx #f lines)
               (ossia-xml-unsupported ctx #f "this drum staff line count")))))
      ((stop-translation-timestep e)
       (let ((score (ly:context-find ctx 'Score)))
         (when (and score
                    (any (lambda (key) (not (equal? (ly:context-property score key)
                                                    (ly:context-property ctx key))))
                         '(measurePosition measureLength timeSignature)))
           (ossia-xml-unsupported ctx #f "independent staff meters")))
       (let ((spec (list (ly:context-property ctx 'clefGlyph "")
                         (ly:context-property ctx 'clefPosition 0)
                         (ly:context-property ctx 'clefTransposition 0)))
             (label (ossia-xml-text (ly:context-property ctx 'instrumentName "")))
             (pitch (ly:context-property ctx 'instrumentTransposition #f)))
         (when (and (ly:pitch? pitch) (not (equal? pitch transposition)))
           (set! transposition pitch)
           (unless (and (= (ly:pitch-steps pitch) 0) (= (ly:pitch-semitones pitch) 0)
                        (= (ossia-xml-time ctx) 0))
             (ossia-xml-emit 'transpose ctx #f (ly:pitch-steps pitch)
                             (ossia-xml-fraction (ly:pitch-semitones pitch)))))
         (unless (equal? spec clef)
           (set! clef spec)
           (apply ossia-xml-emit 'clef ctx #f spec))
         (unless (equal? name label)
           (set! name label)
           (ossia-xml-emit 'name ctx #f label)))))))

#(define (ossia-xml-group ctx)
   (make-engraver
    ((initialize e) (ossia-xml-context ctx))
    ((finalize e)
     (ossia-xml-emit 'name ctx #f
                      (ossia-xml-text (ly:context-property ctx 'instrumentName ""))))))

% The displayed rate follows tempoCountPrecision. The playback rate
% comes from the translated Score, including an explicit tempo override.
#(define (ossia-xml-tempo ctx event)
   (let ((unit (ly:event-property event 'tempo-unit #f))
         (count (ly:event-property event 'metronome-count #f))
         (precision (ly:context-property ctx 'tempoCountPrecision 1/4))
         (playback (ly:context-property ctx 'tempoWholesPerMinute #f))
         (text (ossia-xml-text (ly:event-property event 'text #f))))
     (define (printed n)
       (let* ((step (inexact->exact precision))
              (v (* step (round (/ (inexact->exact n) step)))))
         (number->string (if (integer? v) v (exact->inexact v)))))
     (cond
      ((and (ly:duration? unit) (or (rational? count) (number-pair? count))
            (rational? precision) (positive? precision))
       (let ((label (if (pair? count)
                        (string-append (printed (car count)) "–" (printed (cdr count)))
                        (printed count))))
         (ossia-xml-emit 'tempo ctx event text
           (list (append (list (ly:duration-log unit) (ly:duration-dot-count unit) label)
                         (if (rational? playback)
                             (list (ossia-xml-fraction (inexact->exact (* 4 playback))))
                             '()))))))
      ((ly:duration? unit) (ossia-xml-unsupported ctx event "this metronome marking"))
      ((not (string-null? text)) (ossia-xml-emit 'tempo ctx event text '())))))

% Record explicit nesting before translation. Interleaved events from
% independent voices must never be interpreted as nested repeats.
#(define ossia-xml-nested-voltas (make-hash-table))
#(define (ossia-xml-repeat e event)
   (let* ((kind (car (ly:event-property event 'class)))
          (nested (hash-ref ossia-xml-nested-voltas (ossia-xml-origin event)))
          (tag (cond
                ((and nested (eq? kind 'volta-repeat-start-event)) 'nested-volta-start)
                ((and nested (eq? kind 'volta-repeat-end-event)) 'nested-volta-end)
                (else kind))))
     (ossia-xml-emit tag (ly:translator-context e) event
                   (ly:event-property event 'repeat-count 2)
                   (ly:event-property event 'volta-numbers '())
                   (if (memq tag '(nested-volta-start nested-volta-end))
                       nested (ly:event-property event 'span-direction 0)))))

#(define (ossia-xml-discover-contexts ctx)
   (ossia-xml-context ctx)
   (for-each ossia-xml-discover-contexts (ly:context-children ctx)))

% A standalone music glyph is a visual direction, not a playback jump.
% Inspect the markup before markup->string loses the distinction from text.
#(define (ossia-xml-mark ctx event text)
   (define (glyph? name)
     (let ((glyph (make-musicglyph-markup name)))
       (or (equal? text glyph)
           (equal? text (make-line-markup (list glyph))))))
   (cond ((glyph? "scripts.coda") (ossia-xml-emit 'coda-symbol ctx event))
         ((glyph? "scripts.segno") (ossia-xml-emit 'segno-symbol ctx event))
         (else (ossia-xml-emit 'rehearsal ctx event (ossia-xml-text text)))))

% Keep additive numerators and mixed beat units. If the written unit or
% beat count is fractional, express its exact duration as integral terms.
#(define (ossia-xml-meter meter)
   (define (component pair)
     (and (pair? pair)
          (rational? (cdr pair)) (positive? (cdr pair))
          (let ((beats (if (list? (car pair)) (car pair) (list (car pair))))
                (unit (cdr pair)))
            (and (pair? beats) (every (lambda (b) (and (rational? b) (positive? b))) beats)
                 (let ((factor (apply lcm (denominator unit) (map denominator beats))))
                   (list (map (lambda (b) (* b factor)) beats) (* unit factor)))))))
   (let ((parts (map component (if (list? meter) meter (list meter)))))
     (and (pair? parts) (every identity parts) parts)))

#(define (ossia-xml-score ctx)
   (let ((grid #f) (tempo #f))
     (make-engraver
      (listeners
       ((line-break-event e event)
        (when (eq? (ly:event-property event 'break-permission) 'force)
          (ossia-xml-emit 'system-break ctx event)))
       ((page-break-event e event)
        (when (eq? (ly:event-property event 'break-permission) 'force)
          (ossia-xml-emit 'page-break ctx event)))
       ((tempo-change-event e event) (set! tempo event))
       (volta-repeat-start-event . ossia-xml-repeat)
       (volta-repeat-end-event . ossia-xml-repeat)
       (volta-span-event . ossia-xml-repeat)
       ((fine-event e event) ((ossia-xml-reject "Fine jump") e event))
       ((dal-segno-event e event) ((ossia-xml-reject "D.S. or D.C. jump") e event))
       ((segno-mark-event e event) ((ossia-xml-reject "segno jump") e event))
       ((coda-mark-event e event) ((ossia-xml-reject "coda jump") e event))
       ((ad-hoc-jump-event e event) ((ossia-xml-reject "custom repeat jump") e event)))
      ;; Use the formatted mark so automatic rehearsal letters and custom
      ;; mark formatters agree with the engraved score.
      (acknowledgers
       ((rehearsal-mark-interface e grob source)
        (ossia-xml-mark ctx (ly:grob-property grob 'cause)
                        (ly:grob-property grob 'text))))
      ((initialize e) (ossia-xml-context ctx))
      ((stop-translation-timestep e)
       (ossia-xml-discover-contexts ctx)
       (when tempo
         (ossia-xml-tempo ctx tempo)
         (set! tempo #f))
       (let* ((time (ossia-xml-time ctx))
              (position (ly:moment-main (ly:context-property ctx 'measurePosition (ly:make-moment 0))))
              (len (ly:context-property ctx 'measureLength 1))
              (meter (ly:context-property ctx 'timeSignature '(4 . 4)))
              ;; After an opening grace step LilyPond can report a pickup
              ;; as an offset into the first bar instead of a negative span.
              (pos (if (and grid (zero? time) (rational? len) (< 0 position len))
                       (- position len)
                       position))
              ;; Compare the native bar origin throughout the pickup so
              ;; intermediate skips do not emit another meter change.
              (start (- time position))
              (spec (list start len meter)))
         (if (or (not (ly:context-property ctx 'timing #t))
                 (not (rational? len)) (not (pair? meter)))
             (ossia-xml-unsupported ctx #f "unmetered or unsupported time signature")
             (unless (equal? spec grid)
               (set! grid spec)
               (let ((parts (ossia-xml-meter meter)))
                 (cond
                  ((not parts) (ossia-xml-unsupported ctx #f "an unsupported time signature"))
                  ((and (null? (cdr parts)) (null? (cdaar parts)))
                   (ossia-xml-emit 'grid ctx #f (ossia-xml-fraction pos) (ossia-xml-fraction len)
                                   (caaar parts) (cadar parts)))
                  (else (ossia-xml-emit 'grid ctx #f (ossia-xml-fraction pos) (ossia-xml-fraction len) parts))))))))
      ((finalize e) (ossia-xml-emit 'end ctx #f)))))

#(define (ossia-xml-header key score book)
   (or (any (lambda (scope)
              (and (module? scope)
                   (let ((var (module-variable scope key)))
                     (and var (variable-bound? var) (ossia-xml-text (variable-ref var))))))
            (list (ly:score-header score) (ly:book-header book) (ly:parser-lookup '$defaultheader)))
       ""))

#(set-object-property! 'ossia-xml-after-grace 'music-type? boolean?)
#(define ossia-xml-original-after-grace
   (ly:music-function-extract (ly:parser-lookup 'afterGrace)))
afterGrace =
#(define-music-function (fraction main grace) ((scale?) ly:music? ly:music?)
   (let ((copy (ly:music-deep-copy grace)))
     (music-map (lambda (m)
                  (when (music-is-of-type? m 'note-event)
                    (ly:music-set-property! m 'ossia-xml-after-grace #t))
                  m) copy)
     (ossia-xml-original-after-grace fraction main copy)))

#(define (ossia-xml-unsupported-music music depth)
   (and (ly:music? music)
        (let* ((name (ly:music-property music 'name))
               (volta? (eq? name 'VoltaRepeatedMusic))
               (what (cond
                      ((eq? name 'PartCombineMusic) "partCombine")
                      ((eq? name 'PercentRepeatedMusic) "percent repeats")
                      ((eq? name 'SegnoRepeatedMusic) "segno jumps")
                      ((and volta? (positive? depth))
                       (let ((origin (ossia-xml-origin music)))
                         (if (null? origin)
                             "nested volta repeats without source positions"
                             (begin (hash-set! ossia-xml-nested-voltas origin depth) #f))))
                      (else #f))))
          (if what
              (cons music what)
              (let ((walk (lambda (item) (ossia-xml-unsupported-music item (if volta? (+ depth 1) depth)))))
                (or (walk (ly:music-property music 'element #f))
                    (any walk (ly:music-property music 'elements '()))))))))

#(define (ossia-xml-kind d) (ly:output-def-lookup d 'output-def-kind))
#(define (ossia-xml-book book)
   (set! ossia-xml-books (+ ossia-xml-books 1))
   (let* ((scores (filter ly:score? (ly:book-scores book)))
          (layouts (remove
                    (lambda (score)
                      (let ((defs (ly:score-output-defs score)))
                        (and (pair? defs) (every (lambda (d) (eq? (ossia-xml-kind d) 'midi)) defs))))
                    scores)))
     (if (or (> ossia-xml-books 1) (pair? (ly:book-book-parts book)) (> (length scores) 2)
             (not (= (length layouts) 1)))
         (ossia-xml-line 'reject "MusicXML requires one unambiguous layout score")
         (let* ((score (car layouts))
                (layout (ly:output-def-clone
                         (or (find (lambda (d) (eq? (ossia-xml-kind d) 'layout))
                                   (ly:score-output-defs score))
                             (ly:parser-lookup '$defaultlayout))))
                (paper (ly:parser-lookup '$defaultpaper))
                (music (ly:score-music score))
                (unsupported (ossia-xml-unsupported-music music 0)))
           (when unsupported
             (ossia-xml-line 'reject (string-append "MusicXML export does not support " (cdr unsupported))
                             (ossia-xml-origin (car unsupported))))
           (ossia-xml-line 'metadata
                           (ossia-xml-header 'title score book)
                           (ossia-xml-header 'composer score book)
                           (ossia-xml-header 'poet score book))
           ;; The translation API does not attach the book paper scope to the layout like printing does.
           (module-for-each
            (lambda (sym var)
              (when (and (variable-bound? var) (eq? (ly:output-def-lookup layout sym 'unset) 'unset))
                (ly:output-def-set-variable! layout sym (variable-ref var))))
            (ly:output-def-scope paper))
           (unless unsupported
             (ly:run-translator music layout)
             (ossia-xml-write-glissandi)
             (ossia-xml-write-beams)
             (ossia-xml-write-ties)
             (ossia-xml-write-tuplet-brackets))))
     (force-output ossia-xml-port)))

#(define toplevel-book-handler ossia-xml-book)
#(define default-toplevel-book-handler ossia-xml-book)

\include "tablature.ily"

\layout {
  \context { \Score \consists #ossia-xml-score }
  \context { \Voice \consists #ossia-xml-voice }
  \context { \Staff \consists #ossia-xml-staff }
  \context { \PianoStaff \consists #ossia-xml-group }
  \context { \GrandStaff \consists #ossia-xml-group }
  \context { \StaffGroup \consists #ossia-xml-group }
  \context { \ChoirStaff \consists #ossia-xml-group }
  \context { \Lyrics \consists #ossia-xml-lyrics }
  \context { \ChordNames \consists #ossia-xml-chords }
  \context { \TabStaff \consists #ossia-xml-staff \consists #ossia-xml-tab-staff }
  \context { \TabVoice \consists #ossia-xml-voice \consists #ossia-xml-tab-voice }
  \context { \FretBoards \consists #ossia-xml-chords \consists #ossia-xml-fretboards }
  \context { \DrumStaff \consists #ossia-xml-staff }
  \context { \DrumVoice \consists #ossia-xml-voice }
  \context { \RhythmicStaff \consists #ossia-xml-group }
  \context { \Dynamics \consists #ossia-xml-voice }
}
