target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.RWByteAddressBuffer = type { i32 }
%"class.RWStructuredBuffer<unsigned int>" = type { i32 }
%dx.types.ResBind = type { i32, i32, i32, i8 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.LinAlgMatrixC9M4N16U2S2 = type { i8* }
%dx.types.LinAlgMatrixC8M4N16U2S2 = type { i8* }

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadIdInGroup.i32(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.createHandleFromBinding(i32, %dx.types.ResBind, i32, i1) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgMatrixLoadFromDescriptor.mC9M4N16U2S2(i32, %dx.types.Handle, i32, i32, i32, i32) #1

; Function Attrs: nounwind
declare i32 @dx.op.linAlgMatrixLength.mC9M4N16U2S2(i32, %dx.types.LinAlgMatrixC9M4N16U2S2) #1

; Function Attrs: nounwind
declare float @dx.op.linAlgMatrixGetElement.f32.mC9M4N16U2S2(i32, %dx.types.LinAlgMatrixC9M4N16U2S2, i32) #1

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgMatrixSetElement.mC9M4N16U2S2.mC9M4N16U2S2.f32(i32, %dx.types.LinAlgMatrixC9M4N16U2S2, i32, float) #1

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgFillMatrix.mC9M4N16U2S2.f32(i32, i1, float) #1

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC8M4N16U2S2 @dx.op.linAlgCopyConvertMatrix.mC8M4N16U2S2.mC9M4N16U2S2(i32, %dx.types.LinAlgMatrixC9M4N16U2S2, i1) #1

; Function Attrs: nounwind
declare void @dx.op.linAlgMatrixStoreToDescriptor.mC8M4N16U2S2(i32, %dx.types.LinAlgMatrixC8M4N16U2S2, %dx.types.Handle, i32, i32, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8, i32) #1

define void @run() {
  %1 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 0, i32 0, i32 0, i8 1 }, i32 0, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %1, %dx.types.ResourceProperties { i32 4107, i32 0 })  ; AnnotateHandle(res,props)
  %3 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 1, i32 1, i32 0, i8 1 }, i32 1, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %4 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %3, %dx.types.ResourceProperties { i32 4620, i32 4 })  ; AnnotateHandle(res,props)
  %5 = call i32 @dx.op.threadIdInGroup.i32(i32 95, i32 0)  ; ThreadIdInGroup(component)
  %6 = call %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgMatrixLoadFromDescriptor.mC9M4N16U2S2(i32 325, %dx.types.Handle %2, i32 0, i32 64, i32 0, i32 16)  ; LinAlgMatrixLoadFromDescriptor(handle,offset,stride,layout,align)
  br label %7

; <label>:7                                       ; preds = %14, %0
  %8 = phi i32 [ 0, %0 ], [ %19, %14 ]
  %9 = phi %dx.types.LinAlgMatrixC9M4N16U2S2 [ %6, %0 ], [ %18, %14 ]
  %10 = call i32 @dx.op.linAlgMatrixLength.mC9M4N16U2S2(i32 327, %dx.types.LinAlgMatrixC9M4N16U2S2 %9)  ; LinAlgMatrixLength(matrix)
  %11 = icmp slt i32 %8, %10
  br i1 %11, label %14, label %12

; <label>:12                                      ; preds = %7
  %13 = call %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgFillMatrix.mC9M4N16U2S2.f32(i32 323, i1 true, float 0.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  br label %20

; <label>:14                                      ; preds = %7
  %15 = call float @dx.op.linAlgMatrixGetElement.f32.mC9M4N16U2S2(i32 329, %dx.types.LinAlgMatrixC9M4N16U2S2 %9, i32 %8)  ; LinAlgMatrixGetElement(matrix,threadLocalIndex)
  %16 = uitofp i32 %5 to float
  %17 = fadd fast float %15, %16
  %18 = call %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgMatrixSetElement.mC9M4N16U2S2.mC9M4N16U2S2.f32(i32 330, %dx.types.LinAlgMatrixC9M4N16U2S2 %9, i32 %8, float %17)  ; LinAlgMatrixSetElement(matrix,threadLocalIndex,value)
  %19 = add i32 %8, 1
  br label %7

; <label>:20                                      ; preds = %28, %12
  %21 = phi i32 [ 0, %12 ], [ %32, %28 ]
  %22 = phi %dx.types.LinAlgMatrixC9M4N16U2S2 [ %13, %12 ], [ %31, %28 ]
  %23 = call i32 @dx.op.linAlgMatrixLength.mC9M4N16U2S2(i32 327, %dx.types.LinAlgMatrixC9M4N16U2S2 %9)  ; LinAlgMatrixLength(matrix)
  %24 = icmp slt i32 %21, %23
  br i1 %24, label %28, label %25

; <label>:25                                      ; preds = %20
  %26 = call %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgFillMatrix.mC9M4N16U2S2.f32(i32 323, i1 true, float 4.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  %27 = call %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgFillMatrix.mC9M4N16U2S2.f32(i32 323, i1 true, float 0.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  br label %33

; <label>:28                                      ; preds = %20
  %29 = call float @dx.op.linAlgMatrixGetElement.f32.mC9M4N16U2S2(i32 329, %dx.types.LinAlgMatrixC9M4N16U2S2 %9, i32 %21)  ; LinAlgMatrixGetElement(matrix,threadLocalIndex)
  %30 = fmul fast float %29, 2.000000e+00
  %31 = call %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgMatrixSetElement.mC9M4N16U2S2.mC9M4N16U2S2.f32(i32 330, %dx.types.LinAlgMatrixC9M4N16U2S2 %22, i32 %21, float %30)  ; LinAlgMatrixSetElement(matrix,threadLocalIndex,value)
  %32 = add i32 %21, 1
  br label %20

; <label>:33                                      ; preds = %40, %25
  %34 = phi i32 [ 0, %25 ], [ %45, %40 ]
  %35 = phi %dx.types.LinAlgMatrixC9M4N16U2S2 [ %27, %25 ], [ %44, %40 ]
  %36 = call i32 @dx.op.linAlgMatrixLength.mC9M4N16U2S2(i32 327, %dx.types.LinAlgMatrixC9M4N16U2S2 %9)  ; LinAlgMatrixLength(matrix)
  %37 = icmp slt i32 %34, %36
  br i1 %37, label %40, label %38

; <label>:38                                      ; preds = %33
  %39 = call %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgFillMatrix.mC9M4N16U2S2.f32(i32 323, i1 true, float 0.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  br label %46

; <label>:40                                      ; preds = %33
  %41 = call float @dx.op.linAlgMatrixGetElement.f32.mC9M4N16U2S2(i32 329, %dx.types.LinAlgMatrixC9M4N16U2S2 %9, i32 %34)  ; LinAlgMatrixGetElement(matrix,threadLocalIndex)
  %42 = call float @dx.op.linAlgMatrixGetElement.f32.mC9M4N16U2S2(i32 329, %dx.types.LinAlgMatrixC9M4N16U2S2 %26, i32 %34)  ; LinAlgMatrixGetElement(matrix,threadLocalIndex)
  %43 = fdiv fast float %41, %42
  %44 = call %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgMatrixSetElement.mC9M4N16U2S2.mC9M4N16U2S2.f32(i32 330, %dx.types.LinAlgMatrixC9M4N16U2S2 %35, i32 %34, float %43)  ; LinAlgMatrixSetElement(matrix,threadLocalIndex,value)
  %45 = add i32 %34, 1
  br label %33

; <label>:46                                      ; preds = %53, %38
  %47 = phi i32 [ 0, %38 ], [ %58, %53 ]
  %48 = phi %dx.types.LinAlgMatrixC9M4N16U2S2 [ %39, %38 ], [ %57, %53 ]
  %49 = call i32 @dx.op.linAlgMatrixLength.mC9M4N16U2S2(i32 327, %dx.types.LinAlgMatrixC9M4N16U2S2 %22)  ; LinAlgMatrixLength(matrix)
  %50 = icmp slt i32 %47, %49
  br i1 %50, label %53, label %51

; <label>:51                                      ; preds = %46
  %52 = call %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgFillMatrix.mC9M4N16U2S2.f32(i32 323, i1 true, float 0.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  br label %59

; <label>:53                                      ; preds = %46
  %54 = call float @dx.op.linAlgMatrixGetElement.f32.mC9M4N16U2S2(i32 329, %dx.types.LinAlgMatrixC9M4N16U2S2 %22, i32 %47)  ; LinAlgMatrixGetElement(matrix,threadLocalIndex)
  %55 = call float @dx.op.linAlgMatrixGetElement.f32.mC9M4N16U2S2(i32 329, %dx.types.LinAlgMatrixC9M4N16U2S2 %35, i32 %47)  ; LinAlgMatrixGetElement(matrix,threadLocalIndex)
  %56 = fadd fast float %54, %55
  %57 = call %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgMatrixSetElement.mC9M4N16U2S2.mC9M4N16U2S2.f32(i32 330, %dx.types.LinAlgMatrixC9M4N16U2S2 %48, i32 %47, float %56)  ; LinAlgMatrixSetElement(matrix,threadLocalIndex,value)
  %58 = add i32 %47, 1
  br label %46

; <label>:59                                      ; preds = %67, %51
  %60 = phi i32 [ 0, %51 ], [ %71, %67 ]
  %61 = phi %dx.types.LinAlgMatrixC9M4N16U2S2 [ %52, %51 ], [ %70, %67 ]
  %62 = call i32 @dx.op.linAlgMatrixLength.mC9M4N16U2S2(i32 327, %dx.types.LinAlgMatrixC9M4N16U2S2 %48)  ; LinAlgMatrixLength(matrix)
  %63 = icmp slt i32 %60, %62
  br i1 %63, label %67, label %64

; <label>:64                                      ; preds = %59
  %65 = call %dx.types.LinAlgMatrixC8M4N16U2S2 @dx.op.linAlgCopyConvertMatrix.mC8M4N16U2S2.mC9M4N16U2S2(i32 324, %dx.types.LinAlgMatrixC9M4N16U2S2 %61, i1 false)  ; LinAlgCopyConvertMatrix(srcMatrix,transpose)
  call void @dx.op.linAlgMatrixStoreToDescriptor.mC8M4N16U2S2(i32 331, %dx.types.LinAlgMatrixC8M4N16U2S2 %65, %dx.types.Handle %2, i32 512, i32 32, i32 0, i32 8)  ; LinAlgMatrixStoreToDescriptor(matrix,handle,offset,stride,layout,align)
  %66 = call %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgFillMatrix.mC9M4N16U2S2.f32(i32 323, i1 true, float 1.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  br label %72

; <label>:67                                      ; preds = %59
  %68 = call float @dx.op.linAlgMatrixGetElement.f32.mC9M4N16U2S2(i32 329, %dx.types.LinAlgMatrixC9M4N16U2S2 %48, i32 %60)  ; LinAlgMatrixGetElement(matrix,threadLocalIndex)
  %69 = fsub fast float -0.000000e+00, %68
  %70 = call %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgMatrixSetElement.mC9M4N16U2S2.mC9M4N16U2S2.f32(i32 330, %dx.types.LinAlgMatrixC9M4N16U2S2 %61, i32 %60, float %69)  ; LinAlgMatrixSetElement(matrix,threadLocalIndex,value)
  %71 = add i32 %60, 1
  br label %59

; <label>:72                                      ; preds = %87, %64
  %73 = phi i32 [ 0, %64 ], [ %88, %87 ]
  %74 = call i32 @dx.op.linAlgMatrixLength.mC9M4N16U2S2(i32 327, %dx.types.LinAlgMatrixC9M4N16U2S2 %61)  ; LinAlgMatrixLength(matrix)
  %75 = icmp slt i32 %73, %74
  br i1 %75, label %77, label %76

; <label>:76                                      ; preds = %72
  br label %89

; <label>:77                                      ; preds = %72
  %78 = call float @dx.op.linAlgMatrixGetElement.f32.mC9M4N16U2S2(i32 329, %dx.types.LinAlgMatrixC9M4N16U2S2 %61, i32 %73)  ; LinAlgMatrixGetElement(matrix,threadLocalIndex)
  %79 = call float @dx.op.linAlgMatrixGetElement.f32.mC9M4N16U2S2(i32 329, %dx.types.LinAlgMatrixC9M4N16U2S2 %66, i32 %73)  ; LinAlgMatrixGetElement(matrix,threadLocalIndex)
  %80 = fcmp olt float %78, %79
  br i1 %80, label %81, label %82

; <label>:81                                      ; preds = %77
  br label %89

; <label>:82                                      ; preds = %77
  %83 = call float @dx.op.linAlgMatrixGetElement.f32.mC9M4N16U2S2(i32 329, %dx.types.LinAlgMatrixC9M4N16U2S2 %61, i32 %73)  ; LinAlgMatrixGetElement(matrix,threadLocalIndex)
  %84 = call float @dx.op.linAlgMatrixGetElement.f32.mC9M4N16U2S2(i32 329, %dx.types.LinAlgMatrixC9M4N16U2S2 %66, i32 %73)  ; LinAlgMatrixGetElement(matrix,threadLocalIndex)
  %85 = fcmp ogt float %83, %84
  br i1 %85, label %86, label %87

; <label>:86                                      ; preds = %82
  br label %89

; <label>:87                                      ; preds = %82
  %88 = add i32 %73, 1
  br label %72

; <label>:89                                      ; preds = %86, %81, %76
  %90 = phi i1 [ false, %76 ], [ true, %81 ], [ false, %86 ]
  br i1 %90, label %91, label %94

; <label>:91                                      ; preds = %89
  %92 = call %dx.types.LinAlgMatrixC9M4N16U2S2 @dx.op.linAlgFillMatrix.mC9M4N16U2S2.f32(i32 323, i1 true, float 0.000000e+00)  ; LinAlgFillMatrix(isInputSigned,value)
  %93 = call i32 @dx.op.linAlgMatrixLength.mC9M4N16U2S2(i32 327, %dx.types.LinAlgMatrixC9M4N16U2S2 %92)  ; LinAlgMatrixLength(matrix)
  br label %94

; <label>:94                                      ; preds = %91, %89
  %95 = phi i32 [ 4, %89 ], [ %93, %91 ]
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %4, i32 %5, i32 0, i32 %95, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }

!dx.targetTypes = !{!0, !1}
!llvm.ident = !{!2}
!dx.version = !{!3}
!dx.valver = !{!3}
!dx.shaderModel = !{!4}
!dx.resources = !{!5}
!dx.entryPoints = !{!10}

!0 = !{%dx.types.LinAlgMatrixC9M4N16U2S2 undef, i32 9, i32 4, i32 16, i32 2, i32 2}
!1 = !{%dx.types.LinAlgMatrixC8M4N16U2S2 undef, i32 8, i32 4, i32 16, i32 2, i32 2}
!2 = !{!"slag"}
!3 = !{i32 1, i32 10}
!4 = !{!"cs", i32 6, i32 10}
!5 = !{null, !6, null, null}
!6 = !{!7, !8}
!7 = !{i32 0, %struct.RWByteAddressBuffer* undef, !"numbers", i32 0, i32 0, i32 1, i32 11, i1 false, i1 false, i1 false, null}
!8 = !{i32 1, %"class.RWStructuredBuffer<unsigned int>"* undef, !"found", i32 0, i32 1, i32 1, i32 12, i1 false, i1 false, i1 false, !9}
!9 = !{i32 1, i32 4}
!10 = !{void ()* @run, !"run", null, !5, !11}
!11 = !{i32 0, i64 2207613190160, i32 4, !12}
!12 = !{i32 32, i32 1, i32 1}
