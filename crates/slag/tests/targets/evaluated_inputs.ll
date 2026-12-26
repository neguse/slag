target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.loadInput.i32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.sampleIndex.i32(i32) #0

; Function Attrs: nounwind readnone
declare float @dx.op.evalSampleIndex.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readnone
declare float @dx.op.evalSnapped.f32(i32, i32, i32, i8, i32, i32) #0

; Function Attrs: nounwind readnone
declare float @dx.op.evalCentroid.f32(i32, i32, i32, i8) #0

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #1

define void @fragment() {
  %1 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %2 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %3 = call i32 @dx.op.loadInput.i32(i32 4, i32 3, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %4 = call i32 @dx.op.loadInput.i32(i32 4, i32 3, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %5 = call i32 @dx.op.sampleIndex.i32(i32 90)  ; SampleIndex()
  %6 = call float @dx.op.evalSampleIndex.f32(i32 88, i32 1, i32 1, i8 0, i32 %5)  ; EvalSampleIndex(inputSigId,inputRowIndex,inputColIndex,sampleIndex)
  %7 = call float @dx.op.evalSampleIndex.f32(i32 88, i32 1, i32 1, i8 1, i32 %5)  ; EvalSampleIndex(inputSigId,inputRowIndex,inputColIndex,sampleIndex)
  %8 = call float @dx.op.evalSampleIndex.f32(i32 88, i32 1, i32 1, i8 2, i32 %5)  ; EvalSampleIndex(inputSigId,inputRowIndex,inputColIndex,sampleIndex)
  %9 = call float @dx.op.evalSampleIndex.f32(i32 88, i32 1, i32 1, i8 3, i32 %5)  ; EvalSampleIndex(inputSigId,inputRowIndex,inputColIndex,sampleIndex)
  %10 = and i32 %5, 1
  %11 = call float @dx.op.evalSnapped.f32(i32 87, i32 1, i32 0, i8 0, i32 1, i32 -2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %12 = call float @dx.op.evalSnapped.f32(i32 87, i32 1, i32 0, i8 1, i32 1, i32 -2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %13 = call float @dx.op.evalSnapped.f32(i32 87, i32 1, i32 0, i8 2, i32 1, i32 -2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %14 = call float @dx.op.evalSnapped.f32(i32 87, i32 1, i32 0, i8 3, i32 1, i32 -2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %15 = call float @dx.op.evalSnapped.f32(i32 87, i32 1, i32 1, i8 0, i32 1, i32 -2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %16 = call float @dx.op.evalSnapped.f32(i32 87, i32 1, i32 1, i8 1, i32 1, i32 -2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %17 = call float @dx.op.evalSnapped.f32(i32 87, i32 1, i32 1, i8 2, i32 1, i32 -2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %18 = call float @dx.op.evalSnapped.f32(i32 87, i32 1, i32 1, i8 3, i32 1, i32 -2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %19 = icmp eq i32 %10, 0
  %20 = select i1 %19, float %11, float %15
  %21 = select i1 %19, float %12, float %16
  %22 = select i1 %19, float %13, float %17
  %23 = select i1 %19, float %14, float %18
  %24 = fadd fast float %6, %20
  %25 = fadd fast float %7, %21
  %26 = fadd fast float %8, %22
  %27 = fadd fast float %9, %23
  %28 = fadd fast float %24, %1
  %29 = fadd fast float %25, %2
  %30 = uitofp i32 %3 to float
  %31 = uitofp i32 %4 to float
  %32 = fadd fast float %26, %30
  %33 = fadd fast float %27, %31
  %34 = call float @dx.op.evalCentroid.f32(i32 89, i32 4, i32 1, i8 0)  ; EvalCentroid(inputSigId,inputRowIndex,inputColIndex)
  %35 = call float @dx.op.evalCentroid.f32(i32 89, i32 4, i32 1, i8 1)  ; EvalCentroid(inputSigId,inputRowIndex,inputColIndex)
  %36 = call float @dx.op.evalCentroid.f32(i32 89, i32 4, i32 1, i8 2)  ; EvalCentroid(inputSigId,inputRowIndex,inputColIndex)
  %37 = fadd fast float %28, %34
  %38 = fadd fast float %29, %35
  %39 = fadd fast float %32, %36
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %37)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %38)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %39)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %33)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.viewIdState = !{!4}
!dx.entryPoints = !{!5}

!0 = !{!"slag"}
!1 = !{i32 1, i32 2}
!2 = !{i32 1, i32 8}
!3 = !{!"ps", i32 6, i32 2}
!4 = !{[25 x i32] [i32 23, i32 4, i32 0, i32 0, i32 0, i32 0, i32 1, i32 2, i32 4, i32 8, i32 1, i32 2, i32 4, i32 8, i32 1, i32 2, i32 4, i32 8, i32 0, i32 0, i32 0, i32 0, i32 1, i32 2, i32 4]}
!5 = !{void ()* @fragment, !"fragment", !6, null, null}
!6 = !{!7, !19, null}
!7 = !{!8, !10, !13, !15, !16, !18}
!8 = !{i32 0, !"SV_Position", i8 9, i8 3, !9, i8 4, i32 1, i8 4, i32 0, i8 0, null}
!9 = !{i32 0}
!10 = !{i32 1, !"COLOR", i8 9, i8 0, !11, i8 2, i32 2, i8 4, i32 1, i8 0, !12}
!11 = !{i32 0, i32 1}
!12 = !{i32 3, i32 15}
!13 = !{i32 2, !"FLAT", i8 9, i8 0, !9, i8 1, i32 1, i8 2, i32 3, i8 0, !14}
!14 = !{i32 3, i32 3}
!15 = !{i32 3, !"NUMBERS", i8 5, i8 0, !9, i8 1, i32 1, i8 2, i32 3, i8 2, !14}
!16 = !{i32 4, !"TURN", i8 9, i8 0, !11, i8 2, i32 2, i8 3, i32 4, i8 0, !17}
!17 = !{i32 3, i32 7}
!18 = !{i32 5, !"SV_SampleIndex", i8 5, i8 12, !9, i8 1, i32 1, i8 1, i32 -1, i8 -1, null}
!19 = !{!20}
!20 = !{i32 0, !"SV_Target", i8 9, i8 16, !9, i8 0, i32 1, i8 4, i32 0, i8 0, !12}

target datalayout = "e-m:e-p:32:32-i1:32-i8:8-i16:16-i32:32-i64:64-f16:16-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

; Function Attrs: nounwind readnone
declare i32 @dx.op.loadInput.i32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readnone
declare half @dx.op.evalSnapped.f16(i32, i32, i32, i8, i32, i32) #0

; Function Attrs: nounwind readnone
declare half @dx.op.evalSampleIndex.f16(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #1

define void @small() {
  %1 = call i32 @dx.op.loadInput.i32(i32 4, i32 2, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %2 = call i32 @dx.op.loadInput.i32(i32 4, i32 2, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %3 = call half @dx.op.evalSnapped.f16(i32 87, i32 0, i32 0, i8 0, i32 1, i32 -2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %4 = call half @dx.op.evalSnapped.f16(i32 87, i32 0, i32 0, i8 1, i32 1, i32 -2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %5 = call half @dx.op.evalSnapped.f16(i32 87, i32 0, i32 0, i8 2, i32 1, i32 -2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %6 = call half @dx.op.evalSnapped.f16(i32 87, i32 0, i32 0, i8 3, i32 1, i32 -2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %7 = call half @dx.op.evalSnapped.f16(i32 87, i32 0, i32 0, i8 0, i32 %1, i32 %2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %8 = call half @dx.op.evalSnapped.f16(i32 87, i32 0, i32 0, i8 1, i32 %1, i32 %2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %9 = call half @dx.op.evalSnapped.f16(i32 87, i32 0, i32 0, i8 2, i32 %1, i32 %2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %10 = call half @dx.op.evalSnapped.f16(i32 87, i32 0, i32 0, i8 3, i32 %1, i32 %2)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %11 = fadd fast half %3, %7
  %12 = fadd fast half %4, %8
  %13 = fadd fast half %5, %9
  %14 = fadd fast half %6, %10
  %15 = call half @dx.op.evalSampleIndex.f16(i32 88, i32 1, i32 1, i8 0, i32 0)  ; EvalSampleIndex(inputSigId,inputRowIndex,inputColIndex,sampleIndex)
  %16 = call half @dx.op.evalSampleIndex.f16(i32 88, i32 1, i32 1, i8 1, i32 0)  ; EvalSampleIndex(inputSigId,inputRowIndex,inputColIndex,sampleIndex)
  %17 = fadd fast half %11, %15
  %18 = fadd fast half %12, %16
  %19 = fpext half %17 to float
  %20 = fpext half %18 to float
  %21 = fpext half %13 to float
  %22 = fpext half %14 to float
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %19)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %20)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %21)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %22)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.viewIdState = !{!4}
!dx.entryPoints = !{!5}

!0 = !{!"slag"}
!1 = !{i32 1, i32 2}
!2 = !{i32 1, i32 8}
!3 = !{!"ps", i32 6, i32 2}
!4 = !{[16 x i32] [i32 14, i32 4, i32 1, i32 2, i32 4, i32 8, i32 0, i32 0, i32 0, i32 0, i32 1, i32 2, i32 0, i32 0, i32 15, i32 15]}
!5 = !{void ()* @small, !"small", !6, null, !17}
!6 = !{!7, !15, null}
!7 = !{!8, !11, !14}
!8 = !{i32 0, !"COLOR", i8 8, i8 0, !9, i8 2, i32 1, i8 4, i32 0, i8 0, !10}
!9 = !{i32 0}
!10 = !{i32 3, i32 15}
!11 = !{i32 1, !"TURN", i8 8, i8 0, !12, i8 2, i32 2, i8 2, i32 1, i8 0, !13}
!12 = !{i32 0, i32 1}
!13 = !{i32 3, i32 3}
!14 = !{i32 2, !"STEP", i8 4, i8 0, !9, i8 1, i32 1, i8 2, i32 3, i8 0, !13}
!15 = !{!16}
!16 = !{i32 0, !"SV_Target", i8 9, i8 16, !9, i8 0, i32 1, i8 4, i32 0, i8 0, !10}
!17 = !{i32 0, i64 8388640}
