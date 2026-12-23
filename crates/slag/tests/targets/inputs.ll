target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readnone
declare float @dx.op.attributeAtVertex.f32(i32, i32, i32, i8, i8) #0

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #1

define void @vertices() {
  %1 = call float @dx.op.loadInput.f32(i32 4, i32 6, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %2 = call float @dx.op.loadInput.f32(i32 4, i32 6, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %3 = call float @dx.op.loadInput.f32(i32 4, i32 6, i32 0, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %4 = call float @dx.op.loadInput.f32(i32 4, i32 7, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %5 = call float @dx.op.loadInput.f32(i32 4, i32 7, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %6 = call float @dx.op.loadInput.f32(i32 4, i32 7, i32 0, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  br label %7

; <label>:7                                       ; preds = %18, %0
  %8 = phi float [ 0.000000e+00, %0 ], [ %42, %18 ]
  %9 = phi float [ 0.000000e+00, %0 ], [ %43, %18 ]
  %10 = phi float [ 0.000000e+00, %0 ], [ %44, %18 ]
  %11 = phi i32 [ 0, %0 ], [ %45, %18 ]
  %12 = icmp ult i32 %11, 3
  br i1 %12, label %18, label %13

; <label>:13                                      ; preds = %7
  %14 = fadd fast float %8, %4
  %15 = fadd fast float %9, %5
  %16 = fadd fast float %10, %6
  %17 = call float @dx.op.attributeAtVertex.f32(i32 137, i32 2, i32 0, i8 1, i8 2)  ; AttributeAtVertex(inputSigId,inputRowIndex,inputColIndex,VertexID)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %14)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %15)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %16)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %17)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void

; <label>:18                                      ; preds = %7
  %19 = call float @dx.op.attributeAtVertex.f32(i32 137, i32 1, i32 0, i8 0, i8 0)  ; AttributeAtVertex(inputSigId,inputRowIndex,inputColIndex,VertexID)
  %20 = call float @dx.op.attributeAtVertex.f32(i32 137, i32 1, i32 0, i8 0, i8 1)  ; AttributeAtVertex(inputSigId,inputRowIndex,inputColIndex,VertexID)
  %21 = icmp eq i32 %11, 1
  %22 = select i1 %21, float %20, float %19
  %23 = call float @dx.op.attributeAtVertex.f32(i32 137, i32 1, i32 0, i8 0, i8 2)  ; AttributeAtVertex(inputSigId,inputRowIndex,inputColIndex,VertexID)
  %24 = icmp eq i32 %11, 2
  %25 = select i1 %24, float %23, float %22
  %26 = call float @dx.op.attributeAtVertex.f32(i32 137, i32 1, i32 0, i8 1, i8 0)  ; AttributeAtVertex(inputSigId,inputRowIndex,inputColIndex,VertexID)
  %27 = call float @dx.op.attributeAtVertex.f32(i32 137, i32 1, i32 0, i8 1, i8 1)  ; AttributeAtVertex(inputSigId,inputRowIndex,inputColIndex,VertexID)
  %28 = select i1 %21, float %27, float %26
  %29 = call float @dx.op.attributeAtVertex.f32(i32 137, i32 1, i32 0, i8 1, i8 2)  ; AttributeAtVertex(inputSigId,inputRowIndex,inputColIndex,VertexID)
  %30 = select i1 %24, float %29, float %28
  %31 = call float @dx.op.attributeAtVertex.f32(i32 137, i32 1, i32 0, i8 2, i8 0)  ; AttributeAtVertex(inputSigId,inputRowIndex,inputColIndex,VertexID)
  %32 = call float @dx.op.attributeAtVertex.f32(i32 137, i32 1, i32 0, i8 2, i8 1)  ; AttributeAtVertex(inputSigId,inputRowIndex,inputColIndex,VertexID)
  %33 = select i1 %21, float %32, float %31
  %34 = call float @dx.op.attributeAtVertex.f32(i32 137, i32 1, i32 0, i8 2, i8 2)  ; AttributeAtVertex(inputSigId,inputRowIndex,inputColIndex,VertexID)
  %35 = select i1 %24, float %34, float %33
  %36 = select i1 %21, float %2, float %3
  %37 = icmp eq i32 %11, 0
  %38 = select i1 %37, float %1, float %36
  %39 = fmul fast float %25, %38
  %40 = fmul fast float %30, %38
  %41 = fmul fast float %35, %38
  %42 = fadd fast float %8, %39
  %43 = fadd fast float %9, %40
  %44 = fadd fast float %10, %41
  %45 = add i32 %11, 1
  br label %7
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
!1 = !{i32 1, i32 1}
!2 = !{i32 1, i32 8}
!3 = !{!"ps", i32 6, i32 1}
!4 = !{[33 x i32] [i32 31, i32 4, i32 0, i32 0, i32 0, i32 0, i32 1, i32 2, i32 4, i32 0, i32 0, i32 8, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0]}
!5 = !{void ()* @vertices, !"vertices", !6, null, !25}
!6 = !{!7, !22, null}
!7 = !{!8, !10, !12, !14, !15, !17, !18, !19, !21}
!8 = !{i32 0, !"SV_Position", i8 9, i8 3, !9, i8 4, i32 1, i8 4, i32 0, i8 0, null}
!9 = !{i32 0}
!10 = !{i32 1, !"COLOR", i8 9, i8 0, !9, i8 1, i32 1, i8 3, i32 1, i8 0, !11}
!11 = !{i32 3, i32 7}
!12 = !{i32 2, !"CORNER", i8 9, i8 0, !9, i8 1, i32 1, i8 2, i32 2, i8 0, !13}
!13 = !{i32 3, i32 2}
!14 = !{i32 3, !"NORMAL", i8 9, i8 0, !9, i8 2, i32 1, i8 3, i32 3, i8 0, null}
!15 = !{i32 4, !"FRAME", i8 9, i8 0, !16, i8 2, i32 2, i8 3, i32 4, i8 0, null}
!16 = !{i32 0, i32 1}
!17 = !{i32 5, !"TURN", i8 9, i8 0, !16, i8 2, i32 2, i8 3, i32 6, i8 0, null}
!18 = !{i32 6, !"SV_Barycentrics", i8 9, i8 28, !9, i8 2, i32 1, i8 3, i32 -1, i8 -1, !11}
!19 = !{i32 7, !"SV_Barycentrics", i8 9, i8 28, !20, i8 4, i32 1, i8 3, i32 -1, i8 -1, !11}
!20 = !{i32 1}
!21 = !{i32 8, !"LOD", i8 4, i8 0, !9, i8 1, i32 1, i8 1, i32 1, i8 3, null}
!22 = !{!23}
!23 = !{i32 0, !"SV_Target", i8 9, i8 16, !9, i8 0, i32 1, i8 4, i32 0, i8 0, !24}
!24 = !{i32 3, i32 15}
!25 = !{i32 0, i64 4194304}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

; Function Attrs: nounwind readnone
declare i32 @dx.op.loadInput.i32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readnone
declare float @dx.op.evalCentroid.f32(i32, i32, i32, i8) #0

; Function Attrs: nounwind readnone
declare float @dx.op.dot3.f32(i32, float, float, float, float, float, float) #0

; Function Attrs: nounwind readnone
declare float @dx.op.unary.f32(i32, float) #0

; Function Attrs: nounwind readnone
declare float @dx.op.evalSnapped.f32(i32, i32, i32, i8, i32, i32) #0

; Function Attrs: nounwind readnone
declare float @dx.op.evalSampleIndex.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #1

define void @places() {
  %1 = call i32 @dx.op.loadInput.i32(i32 4, i32 8, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %2 = call float @dx.op.evalCentroid.f32(i32 89, i32 3, i32 0, i8 0)  ; EvalCentroid(inputSigId,inputRowIndex,inputColIndex)
  %3 = call float @dx.op.evalCentroid.f32(i32 89, i32 3, i32 0, i8 1)  ; EvalCentroid(inputSigId,inputRowIndex,inputColIndex)
  %4 = call float @dx.op.evalCentroid.f32(i32 89, i32 3, i32 0, i8 2)  ; EvalCentroid(inputSigId,inputRowIndex,inputColIndex)
  %5 = call float @dx.op.dot3.f32(i32 55, float %2, float %3, float %4, float %2, float %3, float %4)  ; Dot3(ax,ay,az,bx,by,bz)
  %6 = call float @dx.op.unary.f32(i32 25, float %5)  ; Rsqrt(value)
  %7 = fmul fast float %2, %6
  %8 = fmul fast float %3, %6
  %9 = fmul fast float %4, %6
  %10 = call float @dx.op.evalSnapped.f32(i32 87, i32 3, i32 0, i8 0, i32 3, i32 -4)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %11 = call float @dx.op.evalSnapped.f32(i32 87, i32 3, i32 0, i8 1, i32 3, i32 -4)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %12 = call float @dx.op.evalSnapped.f32(i32 87, i32 3, i32 0, i8 2, i32 3, i32 -4)  ; EvalSnapped(inputSigId,inputRowIndex,inputColIndex,offsetX,offsetY)
  %13 = fadd fast float %7, %10
  %14 = fadd fast float %8, %11
  %15 = fadd fast float %9, %12
  %16 = call float @dx.op.evalSampleIndex.f32(i32 88, i32 4, i32 1, i8 0, i32 %1)  ; EvalSampleIndex(inputSigId,inputRowIndex,inputColIndex,sampleIndex)
  %17 = call float @dx.op.evalSampleIndex.f32(i32 88, i32 4, i32 1, i8 1, i32 %1)  ; EvalSampleIndex(inputSigId,inputRowIndex,inputColIndex,sampleIndex)
  %18 = call float @dx.op.evalSampleIndex.f32(i32 88, i32 4, i32 1, i8 2, i32 %1)  ; EvalSampleIndex(inputSigId,inputRowIndex,inputColIndex,sampleIndex)
  %19 = call float @dx.op.evalCentroid.f32(i32 89, i32 5, i32 0, i8 2)  ; EvalCentroid(inputSigId,inputRowIndex,inputColIndex)
  %20 = call float @dx.op.evalCentroid.f32(i32 89, i32 5, i32 1, i8 2)  ; EvalCentroid(inputSigId,inputRowIndex,inputColIndex)
  %21 = fadd fast float %13, %16
  %22 = fadd fast float %14, %17
  %23 = fadd fast float %15, %18
  %24 = fadd fast float %21, %19
  %25 = fadd fast float %22, %20
  %26 = fadd fast float %23, %19
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %24)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %25)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %26)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %3)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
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
!1 = !{i32 1, i32 1}
!2 = !{i32 1, i32 8}
!3 = !{!"ps", i32 6, i32 1}
!4 = !{[33 x i32] [i32 31, i32 4, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 7, i32 0, i32 0, i32 0, i32 0, i32 7, i32 15, i32 7, i32 0, i32 0, i32 0, i32 0, i32 0, i32 1, i32 2, i32 4, i32 0, i32 0, i32 0, i32 5, i32 0, i32 0, i32 0, i32 2]}
!5 = !{void ()* @places, !"places", !6, null, !26}
!6 = !{!7, !23, null}
!7 = !{!8, !10, !11, !12, !14, !16, !18, !19, !21}
!8 = !{i32 0, !"SV_Position", i8 9, i8 3, !9, i8 4, i32 1, i8 4, i32 0, i8 0, null}
!9 = !{i32 0}
!10 = !{i32 1, !"COLOR", i8 9, i8 0, !9, i8 1, i32 1, i8 3, i32 1, i8 0, null}
!11 = !{i32 2, !"CORNER", i8 9, i8 0, !9, i8 1, i32 1, i8 2, i32 2, i8 0, null}
!12 = !{i32 3, !"NORMAL", i8 9, i8 0, !9, i8 2, i32 1, i8 3, i32 3, i8 0, !13}
!13 = !{i32 3, i32 7}
!14 = !{i32 4, !"FRAME", i8 9, i8 0, !15, i8 2, i32 2, i8 3, i32 4, i8 0, !13}
!15 = !{i32 0, i32 1}
!16 = !{i32 5, !"TURN", i8 9, i8 0, !15, i8 2, i32 2, i8 3, i32 6, i8 0, !17}
!17 = !{i32 3, i32 4}
!18 = !{i32 6, !"SV_Barycentrics", i8 9, i8 28, !9, i8 2, i32 1, i8 3, i32 -1, i8 -1, null}
!19 = !{i32 7, !"SV_Barycentrics", i8 9, i8 28, !20, i8 4, i32 1, i8 3, i32 -1, i8 -1, null}
!20 = !{i32 1}
!21 = !{i32 8, !"LOD", i8 4, i8 0, !9, i8 1, i32 1, i8 1, i32 1, i8 3, !22}
!22 = !{i32 3, i32 1}
!23 = !{!24}
!24 = !{i32 0, !"SV_Target", i8 9, i8 16, !9, i8 0, i32 1, i8 4, i32 0, i8 0, !25}
!25 = !{i32 3, i32 15}
!26 = !{i32 0, i64 4194304}
